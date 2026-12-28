use super::*;
#[test]
fn selected_capture_requires_exact_identity_and_preserves_files() {
    let root = root();
    let path = item(&root, "caf\u{e9}");
    let engine = Trash::new_at(root.clone()).unwrap();
    let info = fs::symlink_metadata(&path).unwrap();
    let reference = json!({"path":path,"identity":{"device":info.dev().to_string(),"inode":info.ino().to_string()}});
    let plan = engine
        .prepare(&json!("selected"), Some(&json!([reference])))
        .unwrap();
    assert_eq!(plan["names"], json!(["caf\u{e9}"]));
    assert_eq!(plan["count"], 1);
    assert_eq!(fs::read(&path).unwrap(), b"kept");
    assert!(
        engine.cancel(&plan["token"]).unwrap()["cancelled"]
            .as_bool()
            .unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stale_identity_and_unrecognized_items_fail_without_mutation() {
    let root = root();
    let path = item(&root, "one");
    let engine = Trash::new_at(root.clone()).unwrap();
    let reference = json!({"path":path,"identity":{"device":"1","inode":"1"}});
    assert!(
        engine
            .prepare(&json!("selected"), Some(&json!([reference])))
            .is_err()
    );
    let other = root.join("files/orphan");
    fs::write(&other, b"keep").unwrap();
    assert!(engine.prepare(&json!("empty"), None).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"kept");
    assert_eq!(fs::read(&other).unwrap(), b"keep");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn private_journal_marks_interrupted_work_without_replaying_it() {
    let root = root();
    let path = item(&root, "one");
    let engine = Trash::new_at(root.clone()).unwrap();
    {
        let mut inner = engine.inner.lock().unwrap();
        inner
            .history
            .push(json!({"id":"a".repeat(48),"state":"running","started":1.0,
            "items":[{"state":"deleting"}]}));
        engine.persist(&mut inner).unwrap();
    }
    assert_eq!(
        fs::metadata(root.join(".lumen-deletion"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(root.join(".lumen-deletion/journal.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let restored = Trash::new_at(root.clone()).unwrap();
    let state = restored.status().unwrap();
    assert_eq!(state["operations"][0]["state"], "interrupted");
    assert_eq!(state["operations"][0]["items"][0]["uncertain"], true);
    assert_eq!(fs::read(&path).unwrap(), b"kept");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn symlinked_recovery_directory_is_rejected_before_journal_write() {
    let root = root();
    let path = item(&root, "one");
    let outside = root
        .parent()
        .unwrap()
        .join(format!("lumen-trash-outside-{}", token().unwrap()));
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(".lumen-deletion")).unwrap();
    assert!(Trash::new_at(root.clone()).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"kept");
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir(outside).unwrap();
}
