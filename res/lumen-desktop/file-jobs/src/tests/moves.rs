use super::*;
#[test]
fn copies_moves_and_undoes_without_overwrite() {
    let root = env::temp_dir().join(format!("jobs-transfer-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("a"), b"payload").unwrap();
    let private = source.join("private");
    fs::create_dir(&private).unwrap();
    fs::write(private.join("inside"), b"retained").unwrap();
    let stamp = UNIX_EPOCH + Duration::from_nanos(1_612_345_678_987_654_321);
    File::open(&private)
        .unwrap()
        .set_times(fs::FileTimes::new().set_accessed(stamp).set_modified(stamp))
        .unwrap();
    symlink("/nonexistent-job-fixture", source.join("broken")).unwrap();
    let jobs = Arc::new(Jobs::new(None));
    assert_eq!(
        run(&jobs, "copy", &[&source], &target, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(target.join("source/a")).unwrap(), b"payload");
    assert!(target.join("source/broken").is_symlink());
    assert_eq!(
        fs::metadata(target.join("source/private"))
            .unwrap()
            .modified()
            .unwrap(),
        stamp
    );
    assert_eq!(
        run(&jobs, "copy", &[&source], &target, "skip")["state"],
        "partial"
    );
    assert_eq!(
        run(&jobs, "copy", &[&source], &target, "keep-both")["state"],
        "complete"
    );
    assert!(target.join("source copy 2").exists());
    let item = source.join("a");
    assert_eq!(
        run(&jobs, "move", &[&item], &target, "skip")["state"],
        "complete"
    );
    assert!(!item.exists());
    assert_eq!(
        run(&jobs, "undo", &[], &target, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(&item).unwrap(), b"payload");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_destination_blocks_undo() {
    let root = env::temp_dir().join(format!("jobs-undo-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let item = source.join("a");
    fs::write(&item, b"first").unwrap();
    let jobs = Arc::new(Jobs::new(None));
    assert_eq!(
        run(&jobs, "move", &[&item], &target, "skip")["state"],
        "complete"
    );
    fs::write(target.join("a"), b"new work").unwrap();
    assert_eq!(run(&jobs, "undo", &[], &target, "skip")["state"], "failed");
    assert_eq!(fs::read(target.join("a")).unwrap(), b"new work");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn partial_batch_can_undo_only_completed_moves() {
    let root = env::temp_dir().join(format!("jobs-batch-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let first = source.join("a");
    let second = source.join("b");
    fs::write(&first, b"first").unwrap();
    fs::write(&second, b"second").unwrap();
    fs::write(target.join("b"), b"existing").unwrap();
    let jobs = Arc::new(Jobs::new(None));
    let result = run(&jobs, "move", &[&first, &second], &target, "skip");
    assert_eq!(result["state"], "partial");
    assert_eq!(result["completed"], 1);
    assert_eq!(fs::read(&second).unwrap(), b"second");
    assert_eq!(fs::read(target.join("b")).unwrap(), b"existing");
    assert_eq!(
        run(&jobs, "undo", &[], &target, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(&first).unwrap(), b"first");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cross_device_move_can_be_undone() {
    let external = Path::new("/dev/shm");
    if !external.is_dir()
        || fs::metadata(external).unwrap().dev() == fs::metadata(env::temp_dir()).unwrap().dev()
    {
        return;
    }
    let root = env::temp_dir().join(format!("jobs-cross-{}", uuid().unwrap()));
    let target = external.join(format!("jobs-cross-{}", uuid().unwrap()));
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(source.join("a"), b"cross device").unwrap();
    let jobs = Arc::new(Jobs::new(None));
    assert_eq!(
        run(&jobs, "move", &[&source], &target, "skip")["state"],
        "complete"
    );
    assert!(!source.exists());
    assert_eq!(fs::read(target.join("source/a")).unwrap(), b"cross device");
    assert_eq!(
        run(&jobs, "undo", &[], &target, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(source.join("a")).unwrap(), b"cross device");
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(target).unwrap();
}
