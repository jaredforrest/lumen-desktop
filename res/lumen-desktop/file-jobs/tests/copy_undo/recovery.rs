use super::*;
#[test]
fn endpoint_collisions_and_partial_batch_only_undo_created_outputs() {
    let s = Service::new();
    let a = s.root.join("source/a");
    let b = s.root.join("source/b");
    fs::write(&a, b"copy a").unwrap();
    fs::write(&b, b"copy b").unwrap();
    fs::write(s.root.join("target/a"), b"pre-existing").unwrap();
    assert_eq!(
        s.run("copy", &[a.clone()], "keep-both")["state"],
        "complete"
    );
    assert!(s.root.join("target/a copy 2").exists());
    assert_eq!(s.run("undo", &[], "skip")["state"], "complete");
    assert!(!s.root.join("target/a copy 2").exists());
    assert_eq!(fs::read(s.root.join("target/a")).unwrap(), b"pre-existing");
    let partial = s.run("copy", &[a.clone(), b.clone()], "skip");
    assert_eq!(partial["state"], "partial");
    assert_eq!(partial["completed"], 1);
    assert_eq!(s.run("undo", &[], "skip")["state"], "complete");
    assert!(!s.root.join("target/b").exists());
    assert_eq!(fs::read(s.root.join("target/a")).unwrap(), b"pre-existing");
    assert_eq!(fs::read(a).unwrap(), b"copy a");
    assert_eq!(fs::read(b).unwrap(), b"copy b");
}
#[test]
fn endpoint_copy_limits_warn_without_failing_successful_copy() {
    for kind in ["bytes", "depth"] {
        let s = Service::new();
        let source = s.root.join("source/item");
        if kind == "bytes" {
            let file = fs::File::create(&source).unwrap();
            file.set_len(64 * 1024 * 1024 + 1).unwrap();
        } else {
            let mut path = source.clone();
            for _ in 0..66 {
                path = path.join("d");
            }
            fs::create_dir_all(path).unwrap();
        }
        let copy = s.run("copy", &[source.clone()], "skip");
        assert_eq!(copy["state"], "complete", "{copy}");
        assert!(copy["errors"].as_array().unwrap().is_empty());
        assert!(
            copy["undoWarning"]
                .as_str()
                .unwrap()
                .contains("Undo unavailable")
        );
        assert_eq!(s.state()["canUndo"], false);
        assert!(source.exists());
        assert!(s.root.join("target/item").exists());
    }
}
#[test]
fn endpoint_trash_preflight_and_post_publication_failure_preserve_data() {
    for kind in ["bad-root", "unwritable-info"] {
        let s = Service::new();
        let source = s.root.join("source/a");
        fs::write(&source, b"source remains").unwrap();
        assert_eq!(
            s.run("copy", &[source.clone()], "skip")["state"],
            "complete"
        );
        if kind == "bad-root" {
            fs::write(s.root.join("data/Trash"), b"existing non-folder").unwrap();
        } else {
            fs::create_dir_all(s.root.join("data/Trash/info")).unwrap();
            fs::set_permissions(
                s.root.join("data/Trash/info"),
                fs::Permissions::from_mode(0o500),
            )
            .unwrap();
        }
        let undo = s.run("undo", &[], "skip");
        assert_eq!(undo["state"], "failed", "{kind}: {undo}");
        assert_eq!(fs::read(&source).unwrap(), b"source remains");
        if kind == "bad-root" {
            assert_eq!(
                fs::read(s.root.join("target/a")).unwrap(),
                b"source remains"
            );
        } else {
            let recovery = PathBuf::from(
                undo["recoveryPath"]
                    .as_str()
                    .expect("failed publish exposes data"),
            );
            assert_eq!(fs::read(recovery).unwrap(), b"source remains");
            assert!(
                undo["undoMessage"]
                    .as_str()
                    .unwrap()
                    .to_lowercase()
                    .contains("recoverable")
            );
            assert_eq!(s.state()["canUndo"], false);
        }
    }
}
#[test]
fn endpoint_cross_volume_trash_refuses_before_claim() {
    use std::os::unix::fs::MetadataExt;
    let s = Service::new();
    let shm = Path::new("/dev/shm");
    if !shm.is_dir() || fs::metadata(shm).unwrap().dev() == fs::metadata(&s.root).unwrap().dev() {
        eprintln!("Cross-volume endpoint case unavailable in this environment");
        return;
    }
    let other = shm.join(format!("lcu-{}", s.child.id()));
    fs::create_dir(&other).unwrap();
    fs::set_permissions(&other, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir(s.root.join("data")).unwrap();
    std::os::unix::fs::symlink(&other, s.root.join("data")).unwrap();
    let source = s.root.join("source/a");
    fs::write(&source, b"cross-volume retained").unwrap();
    assert_eq!(
        s.run("copy", &[source.clone()], "skip")["state"],
        "complete"
    );
    let undo = s.run("undo", &[], "skip");
    assert_eq!(undo["state"], "failed");
    assert!(undo["errors"].to_string().contains("same volume"));
    assert_eq!(
        fs::read(s.root.join("target/a")).unwrap(),
        b"cross-volume retained"
    );
    assert_eq!(fs::read(source).unwrap(), b"cross-volume retained");
    fs::remove_dir_all(other).unwrap();
}
