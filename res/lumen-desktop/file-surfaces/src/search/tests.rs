use super::*;
#[test]
fn scoped_search_filters_ranking_and_dirty_changes() {
    // This test checks the index and query contract without a packaged tag service.
    unsafe {
        std::env::set_var("LUMEN_FILE_TAGS_BIN", "cat");
    }
    assert_eq!(normalize("Straße É"), "strasse e");
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("files");
    fixtures(&root);
    let (changes, registered) = std::sync::mpsc::channel();
    let index = Index::new(
        vec![root.clone()],
        temp.path().join("index/index.sqlite"),
        changes,
        Arc::new(|_| {}),
    )
    .unwrap();
    assert!(index.begin_scan(true));
    index.scan();
    let registered = (0..3)
        .map(|_| registered.recv_timeout(Duration::from_secs(1)).unwrap())
        .collect::<HashSet<_>>();
    assert!(registered.contains(&root));
    filters(&index, &root);
    fs::write(root.join("new.txt"), b"new").unwrap();
    index.refresh_dirty(HashSet::from([root.clone()]));
    assert_eq!(
        index.search("new.txt").unwrap()["results"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fs::rename(root.join("new.txt"), root.join("renamed.txt")).unwrap();
    index.refresh_dirty(HashSet::from([root.clone()]));
    assert_eq!(
        index.search("renamed.txt").unwrap()["results"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        index.search("new.txt").unwrap()["results"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    index.close();
}
fn fixtures(root: &Path) {
    fs::create_dir_all(root.join("Documents")).unwrap();
    fs::create_dir(root.join("Other")).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    for name in [
        "Documents/report.txt",
        "Documents/report old.txt",
        "Other/report.txt",
        "node_modules/hidden.txt",
    ] {
        fs::write(root.join(name), b"sample").unwrap();
    }
    for (name, day) in [
        ("Documents/report.txt", 10),
        ("Documents/report old.txt", 1),
        ("Other/report.txt", 10),
    ] {
        let file = fs::File::options()
            .write(true)
            .open(root.join(name))
            .unwrap();
        let stamp = chrono::NaiveDate::from_ymd_opt(2026, 1, day)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .unwrap()
            .timestamp() as u64;
        file.set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(stamp)))
            .unwrap();
    }
}
fn filters(index: &Index, root: &Path) {
    let results = index.search("report in:Documents ext:txt").unwrap();
    assert_eq!(results["results"].as_array().unwrap().len(), 2);
    let first = &results["results"][0];
    let path = first["path"].as_str().unwrap();
    let token = first["token"].as_str().unwrap();
    assert!(index.selected(path, token).is_ok());
    assert!(index.selected(path, "stale").is_err());
    assert!(index.search("tag:unknown").is_err());
    let dated = index
        .search("report in:Documents since:2026-01-02 before:2026-02-01 ext:txt")
        .unwrap();
    assert_eq!(dated["results"].as_array().unwrap().len(), 1);
    assert_eq!(dated["results"][0]["title"], "report.txt");
    assert_eq!(
        index.search("report.txt ext:txt").unwrap()["results"][0]["title"],
        "report.txt"
    );
    assert_eq!(
        index.search("ext:txt").unwrap()["results"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(index.search("since:2026-02-31").is_err());
    assert!(
        index
            .allowed(root.join("node_modules/hidden.txt").to_str().unwrap())
            .is_err()
    );
}

#[test]
fn damaged_status_stops_rescan_and_reports_partial_results() {
    let temp = tempfile::tempdir().unwrap();
    let (changes, _receiver) = std::sync::mpsc::channel();
    let index = Index::new(
        vec![temp.path().to_owned()],
        temp.path().join("cache/index.sqlite"),
        changes,
        Arc::new(|_| {}),
    ).unwrap();
    let status = &index.status;
    assert!(std::panic::catch_unwind(|| {
        let _guard = status.lock();
        panic!("interrupted index update");
    }).is_err());
    assert!(!index.begin_scan(true));
    let report = index.status();
    assert_eq!(report["limited"], true);
    assert_eq!(report["scanning"], false);
    assert!(report["error"].is_string());
}
