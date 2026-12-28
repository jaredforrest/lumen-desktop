use super::*;
#[test]
fn confirmed_item_is_deleted_once_and_restart_does_not_replay() {
    let root = root();
    let path = item(&root, "one");
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let info = fs::symlink_metadata(&path).unwrap();
    let reference = json!({"path":path,"identity":{"device":info.dev().to_string(),"inode":info.ino().to_string()}});
    let plan = engine
        .prepare(&json!("selected"), Some(&json!([reference])))
        .unwrap();
    assert!(path.exists());
    engine.confirm(&plan["token"], false).unwrap();
    assert_eq!(finished(&engine)["state"], "complete");
    assert!(!path.exists());
    assert!(!root.join("info/one.trashinfo").exists());
    engine.close();
    drop(engine);
    fs::write(&path, b"later arrival").unwrap();
    let restored = Arc::new(Trash::new_at(root.clone()).unwrap());
    let duplicate = restored.confirm(&plan["token"], false).unwrap();
    assert_eq!(duplicate["operations"][0]["state"], "complete");
    assert_eq!(fs::read(&path).unwrap(), b"later arrival");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_record_and_late_descendant_are_kept() {
    let root = root();
    let path = item(&root, "folder");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    fs::write(path.join("child"), b"captured").unwrap();
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    fs::write(path.join("later"), b"late").unwrap();
    engine.confirm(&plan["token"], false).unwrap();
    assert_eq!(finished(&engine)["state"], "partial");
    assert_eq!(fs::read(path.join("later")).unwrap(), b"late");
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    let record = root.join("info/folder.trashinfo");
    fs::rename(&record, root.join("info/old.trashinfo")).unwrap();
    fs::write(&record, b"replacement").unwrap();
    engine.confirm(&plan["token"], false).unwrap();
    assert_eq!(finished(&engine)["state"], "partial");
    assert_eq!(fs::read(&record).unwrap(), b"replacement");
    assert!(path.exists());
    engine.close();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn symlink_deletion_never_touches_its_target() {
    let root = root();
    let path = item(&root, "link");
    let outside = root.join("outside");
    fs::write(&outside, b"untouched").unwrap();
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&outside, &path).unwrap();
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    engine.confirm(&plan["token"], false).unwrap();
    assert_eq!(finished(&engine)["state"], "complete");
    assert_eq!(fs::read(&outside).unwrap(), b"untouched");
    assert!(fs::symlink_metadata(&path).is_err());
    engine.close();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rollback_never_overwrites_a_later_arrival() {
    let root = root();
    let path = item(&root, "one");
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let late_path = path.clone();
    *engine.after_stage.lock().unwrap() = Some(Box::new(move || {
        fs::write(&late_path, b"later arrival").unwrap();
        Err("synthetic deletion failure".into())
    }));
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    engine.confirm(&plan["token"], false).unwrap();
    let result = finished(&engine);
    assert_eq!(result["state"], "partial");
    assert_eq!(result["items"][0]["state"], "kept");
    assert_eq!(fs::read(&path).unwrap(), b"later arrival");
    let recovery = PathBuf::from(result["items"][0]["recoveryPath"].as_str().unwrap());
    assert_eq!(fs::read(recovery.join("data")).unwrap(), b"kept");
    assert!(recovery.join("record.trashinfo").exists());
    engine.close();
    fs::remove_dir_all(root).unwrap();
}
