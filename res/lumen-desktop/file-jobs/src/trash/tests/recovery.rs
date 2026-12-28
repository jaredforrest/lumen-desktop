use super::*;
#[test]
fn root_replacement_blocks_confirmation_without_touching_replacement() {
    let root = root();
    let path = item(&root, "one");
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    let retired = root.with_file_name(format!("retired-{}", token().unwrap()));
    fs::rename(&root, &retired).unwrap();
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir(root.join("files")).unwrap();
    fs::create_dir(root.join("info")).unwrap();
    fs::set_permissions(root.join("files"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(root.join("info"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.join("files/one"), b"replacement").unwrap();
    assert!(engine.confirm(&plan["token"], false).is_err());
    assert_eq!(fs::read(root.join("files/one")).unwrap(), b"replacement");
    assert_eq!(fs::read(retired.join("files/one")).unwrap(), b"kept");
    assert!(!root.join(".lumen-deletion").exists());
    assert!(!path.exists() || fs::read(&path).unwrap() == b"replacement");
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(retired).unwrap();
}

#[test]
fn recovery_directory_replacement_blocks_confirmation() {
    let root = root();
    let path = item(&root, "one");
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    {
        let mut inner = engine.inner.lock().unwrap();
        engine.persist(&mut inner).unwrap();
    }
    let retired = root.join("retired-recovery");
    fs::rename(root.join(".lumen-deletion"), &retired).unwrap();
    fs::create_dir(root.join(".lumen-deletion")).unwrap();
    fs::set_permissions(
        root.join(".lumen-deletion"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    assert!(engine.confirm(&plan["token"], false).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"kept");
    assert!(
        fs::read_dir(root.join(".lumen-deletion"))
            .unwrap()
            .next()
            .is_none()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn child_arriving_after_staging_remains_in_recovery() {
    let root = root();
    let path = item(&root, "folder");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    fs::write(path.join("child"), b"captured").unwrap();
    let engine = Arc::new(Trash::new_at(root.clone()).unwrap());
    let plan = engine.prepare(&json!("empty"), None).unwrap();
    let stage = root
        .join(".lumen-deletion")
        .join(format!("{}-0", plan["token"].as_str().unwrap()));
    *engine.after_stage.lock().unwrap() = Some(Box::new(move || {
        fs::write(stage.join("data/later"), b"late").unwrap();
        Ok(())
    }));
    engine.confirm(&plan["token"], false).unwrap();
    let result = finished(&engine);
    assert_eq!(result["state"], "partial");
    assert_eq!(result["items"][0]["removedNodes"], 1);
    let recovery = PathBuf::from(result["items"][0]["recoveryPath"].as_str().unwrap());
    assert_eq!(fs::read(recovery.join("data/later")).unwrap(), b"late");
    assert!(recovery.join("record.trashinfo").exists());
    engine.close();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn public_failure_budget_is_reserved_before_any_deletion() {
    let root = root();
    for index in 0..600 {
        item(&root, &format!("item-{index:04}-{}", "x".repeat(180)));
    }
    let engine = Trash::new_at(root.clone()).unwrap();
    let error = engine.prepare(&json!("empty"), None).unwrap_err();
    assert!(
        error.contains("budget") || error.contains("journal"),
        "{error}"
    );
    assert!(engine.inner.lock().unwrap().pending.is_empty());
    assert!(!root.join(".lumen-deletion").exists());
    assert_eq!(fs::read_dir(root.join("files")).unwrap().count(), 600);
    fs::remove_dir_all(root).unwrap();
}
