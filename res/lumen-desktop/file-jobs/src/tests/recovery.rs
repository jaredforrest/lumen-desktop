use super::*;
#[test]
fn trash_restore_preserves_collisions_and_long_names() {
    let root = env::temp_dir().join(format!("jobs-trash-{}", uuid().unwrap()));
    fs::create_dir(&root).unwrap();
    let result = std::process::Command::new(env::current_exe().unwrap())
        .args(["--exact", "tests::recovery::isolated_trash_case"])
        .env("XDG_DATA_HOME", root.join("data"))
        .env("LUMEN_TRASH_CASE", &root)
        .status().unwrap();
    assert!(result.success());
    assert!(root.join("verified").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn isolated_trash_case() {
    let Some(root) = env::var_os("LUMEN_TRASH_CASE").map(PathBuf::from) else { return; };
    assert_eq!(env::var_os("XDG_DATA_HOME"), Some(root.join("data").into_os_string()));
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    let jobs = Arc::new(Jobs::new(None));
    let item = source.join("a");
    fs::write(&item, b"recover").unwrap();
    assert_eq!(
        run(&jobs, "trash", &[&item], &source, "skip")["state"],
        "complete"
    );
    let rows = trash_items().unwrap();
    assert!(rows[0]["identity"]["inode"].as_str().is_some());
    assert_eq!(rows[0]["renameFollow"], true);
    let stored = PathBuf::from(rows[0]["path"].as_str().unwrap());
    fs::write(&item, b"new").unwrap();
    assert_eq!(
        run(&jobs, "restore", &[&stored], &source, "skip")["state"],
        "partial"
    );
    assert_eq!(fs::read(&item).unwrap(), b"new");
    assert!(stored.exists());
    fs::remove_file(&item).unwrap();
    assert_eq!(
        run(&jobs, "restore", &[&stored], &source, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(&item).unwrap(), b"recover");
    let long = source.join("x".repeat(255));
    fs::write(&long, b"long").unwrap();
    assert_eq!(
        run(&jobs, "trash", &[&long], &source, "skip")["state"],
        "complete"
    );
    let stored = PathBuf::from(trash_items().unwrap()[0]["path"].as_str().unwrap());
    assert_eq!(
        run(&jobs, "restore", &[&stored], &source, "skip")["state"],
        "complete"
    );
    assert_eq!(fs::read(&long).unwrap(), b"long");
    fs::write(root.join("verified"), b"ok").unwrap();

}

#[test]
fn cancellation_token_stops_copy_before_publish() {
    let root = env::temp_dir().join(format!("jobs-cancel-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("a"), b"retained").unwrap();
    let jobs = Jobs::new(None);
    jobs.inner
        .lock()
        .unwrap()
        .tokens
        .insert("cancelled".into(), Arc::new(AtomicBool::new(true)));
    assert!(jobs.check("cancelled").unwrap_err().contains("Cancelled"));
    assert!(
        jobs.transfer("cancelled", &source, &target.join("source"), false, "skip")
            .unwrap_err()
            .contains("Cancelled")
    );
    assert!(source.join("a").exists());
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn special_files_are_rejected_without_partial_output() {
    let root = env::temp_dir().join(format!("jobs-special-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let pipe = source.join("pipe");
    let path = CString::new(pipe.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    let jobs = Arc::new(Jobs::new(None));
    assert_eq!(
        run(&jobs, "copy", &[&pipe], &target, "skip")["state"],
        "partial"
    );
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    fs::remove_dir_all(root).unwrap();
}
