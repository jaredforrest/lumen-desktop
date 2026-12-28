use super::*;
#[test]
fn copy_uses_times_captured_before_source_enumeration() {
    let root = env::temp_dir().join(format!("jobs-observed-times-{}", uuid().unwrap()));
    let source = root.join("source");
    let destination = root.join("copy");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("payload"), b"contents").unwrap();
    let old = UNIX_EPOCH + Duration::from_nanos(1_512_345_678_123_456_789);
    for path in [&source, &source.join("payload")] {
        File::open(path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_accessed(old))
            .unwrap();
    }
    let (_, observed) = snapshot_metadata(&source).unwrap();
    // Deterministically model an atime-updating filesystem on every host.
    for path in [&source, &source.join("payload")] {
        File::open(path)
            .unwrap()
            .set_times(
                fs::FileTimes::new().set_accessed(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            )
            .unwrap();
    }
    Jobs::new(None)
        .copy("test", &source, &destination, &observed)
        .unwrap();
    for path in [&destination, &destination.join("payload")] {
        assert_eq!(fs::metadata(path).unwrap().accessed().unwrap(), old);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recursive_copy_preserves_directory_modes_times_and_literal_symlinks() {
    let root = env::temp_dir().join(format!("jobs-metadata-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    let outside = root.join("outside");
    fs::create_dir_all(source.join("private")).unwrap();
    fs::create_dir(source.join("public")).unwrap();
    fs::create_dir(&target).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(source.join("private/payload"), b"private").unwrap();
    fs::write(outside.join("keep"), b"external").unwrap();
    symlink(&outside, source.join("linked")).unwrap();
    symlink(source.join("absent"), source.join("broken")).unwrap();
    let expected = set_directory_metadata(&source);
    let jobs = Arc::new(Jobs::new(None));
    let copied_job = run(&jobs, "copy", &[&source], &target, "skip");
    assert_eq!(copied_job["state"], "complete", "{copied_job}");
    let copied = target.join("source");
    for (relative, mode, atime, mtime) in expected {
        let info = fs::metadata(copied.join(relative)).unwrap();
        assert_eq!(info.mode() & 0o7777, mode);
        assert_eq!(
            info.atime() as u64 * 1_000_000_000 + info.atime_nsec() as u64,
            atime
        );
        assert_eq!(
            info.mtime() as u64 * 1_000_000_000 + info.mtime_nsec() as u64,
            mtime
        );
    }
    assert_eq!(fs::read_link(copied.join("linked")).unwrap(), outside);
    assert_eq!(
        fs::read_link(copied.join("broken")).unwrap(),
        source.join("absent")
    );
    assert_eq!(fs::read(outside.join("keep")).unwrap(), b"external");
    let collision = run(&jobs, "copy", &[&source], &target, "skip");
    assert_eq!(collision["state"], "partial", "{collision}");
    assert_eq!(
        fs::read(copied.join("private/payload")).unwrap(),
        b"private"
    );
    for directory in [
        source.join("private"),
        source.clone(),
        copied.join("private"),
        copied,
    ] {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::remove_dir_all(root).unwrap();
}

fn set_directory_metadata(source: &PathBuf) -> Vec<(PathBuf, u32, u64, u64)> {
    let private = source.join("private");
    let public = source.join("public");
    let directories = [(source, 0o555), (&private, 0o500), (&public, 0o755)];
    directories
        .iter()
        .enumerate()
        .map(|(index, (path, mode))| {
            fs::set_permissions(path, fs::Permissions::from_mode(*mode)).unwrap();
            let atime = 1_512_345_678_123_456_789_u64 + index as u64;
            let mtime = 1_612_345_678_987_654_321_u64 + index as u64;
            File::open(path)
                .unwrap()
                .set_times(
                    fs::FileTimes::new()
                        .set_accessed(UNIX_EPOCH + Duration::from_nanos(atime))
                        .set_modified(UNIX_EPOCH + Duration::from_nanos(mtime)),
                )
                .unwrap();
            (
                path.strip_prefix(&source).unwrap().to_path_buf(),
                *mode,
                atime,
                mtime,
            )
        })
        .collect()
}
