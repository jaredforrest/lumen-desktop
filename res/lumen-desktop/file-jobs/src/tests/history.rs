use super::*;
#[test]
fn request_fingerprint_matches_existing_python_journal_format() {
    assert_eq!(
        request_fingerprint("move", &["/tmp/é".into()], json!("/tmp/a"), "skip"),
        "29240a871840c442e8d940e4bf6600a64d1339661cb8c726e16d30f07b68a260"
    );
}

#[test]
fn duplicate_request_returns_original_receipt_across_restart() {
    let root = env::temp_dir().join(format!("jobs-request-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let item = source.join("one");
    fs::write(&item, "content").unwrap();
    let journal = root.join("journal.json");
    let jobs = Arc::new(Jobs::new(Some(journal.clone())));
    let request = json!({"operation":"copy","paths":[item],"destination":target,
        "conflict":"keep-both","requestId":"fixture-copy-1"});
    let id = jobs.start(request.clone()).unwrap()["job"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(wait(&jobs, &id)["state"], "complete");
    assert_eq!(jobs.start(request.clone()).unwrap()["job"], id);
    assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    let restarted = Arc::new(Jobs::new(Some(journal)));
    assert_eq!(restarted.start(request.clone()).unwrap()["job"], id);
    let mut changed = request;
    changed["conflict"] = json!("skip");
    assert!(
        restarted
            .start(changed)
            .unwrap_err()
            .contains("different operation")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn copied_files_and_directories_preserve_colour_tags() {
    let root = env::temp_dir().join(format!("jobs-tags-{}", uuid().unwrap()));
    let source = root.join("source");
    let target = root.join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let file = source.join("item");
    fs::write(&file, "content").unwrap();
    let name = CString::new("user.lumen.tags.v1").unwrap();
    let value = br#"{"version":1,"tags":["green"]}"#;
    for path in [&source, &file] {
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: The test path and attribute are terminated and value spans the stated bytes.
        if unsafe {
            libc::lsetxattr(
                path.as_ptr(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
            )
        } != 0
        {
            if std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOTSUP) {
                fs::remove_dir_all(root).unwrap();
                return;
            }
            panic!(
                "Could not create tag fixture: {}",
                std::io::Error::last_os_error()
            );
        }
    }
    let jobs = Arc::new(Jobs::new(None));
    assert_eq!(
        run(&jobs, "copy", &[&source], &target, "skip")["state"],
        "complete"
    );
    for path in [target.join("source"), target.join("source/item")] {
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        let mut read = [0_u8; 128];
        // SAFETY: The terminated path and name outlive the write into the sized read array.
        let size = unsafe {
            libc::lgetxattr(
                path.as_ptr(),
                name.as_ptr(),
                read.as_mut_ptr().cast(),
                read.len(),
            )
        };
        assert_eq!(&read[..size as usize], value);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn interrupted_history_does_not_replay() {
    let root = env::temp_dir().join(format!("jobs-history-{}", uuid().unwrap()));
    fs::create_dir(&root).unwrap();
    let journal = root.join("history.json");
    fs::write(
        &journal,
        r#"[{"id":"old","state":"running","operation":"move","errors":[],"started":1}]"#,
    )
    .unwrap();
    let jobs = Jobs::new(Some(journal.clone()));
    assert_eq!(jobs.state()["jobs"][0]["state"], "interrupted");
    assert_eq!(jobs.state()["canUndo"], false);
    fs::write(journal, b"{").unwrap();
    assert_ne!(
        Jobs::new(Some(root.join("history.json"))).state()["historyWarning"],
        ""
    );
    fs::remove_dir_all(root).unwrap();
}
