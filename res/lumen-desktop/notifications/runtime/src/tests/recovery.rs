use super::*;
#[test]
fn restore_keeps_valid_rows_and_strips_process_state() {
    let root = fixture("valid");
    let file = root.join("history.json");
    let mut saved = row(7);
    saved["active"] = json!(true);
    saved["sender"] = json!(":1.22");
    saved["actions"] = json!({"bad":["shape"]});
    saved["heldBy"] = json!(["bad"]);
    fs::write(
        &file,
        json!({"rows":[saved],"dnd":true,"nextId":8}).to_string(),
    )
    .unwrap();
    let restored = restore_history(&file, false).unwrap();
    assert_eq!(restored.rows.len(), 1);
    assert!(restored.dnd);
    assert_eq!(restored.next_id, 8);
    assert!(!restored.rows[0].active);
    assert!(restored.rows[0].actions.is_empty());
    assert!(restored.rows[0].sender.is_empty());
    assert!(restored.rows[0].held_by.is_none());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn invalid_rows_preserve_neighbours_and_image_backup() {
    let root = fixture("bad-row");
    let file = root.join("history.json");
    let image = root.join("image-8.png");
    fs::write(&image, b"attachment fixture").unwrap();
    let raw =
        json!({"rows":[Value::Null,row(7),json!({"id":1}),row(8),row(7)],"dnd":true,"nextId":8})
            .to_string();
    fs::write(&file, &raw).unwrap();
    let core = Core::new(root.clone(), BTreeMap::new(), false).unwrap();
    assert_eq!(
        core.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![7, 8]
    );
    let backups: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_str()
                .is_some_and(|name| name.starts_with("history-invalid-") && name.ends_with(".json"))
        })
        .collect();
    assert_eq!(
        backups.len(),
        1,
        "Exactly one invalid-history quarantine must be created"
    );
    let backup = &backups[0];
    assert_eq!(fs::read(&backup).unwrap(), raw.as_bytes());
    assert_eq!(
        fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::read(backup.with_extension("images").join("image-8.png")).unwrap(),
        b"attachment fixture"
    );
    assert!(!image.exists());
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn malformed_json_is_quarantined() {
    let root = fixture("nested");
    let file = root.join("history.json");
    let mut raw = b"{\"rows\":".to_vec();
    raw.extend(vec![b'['; 20000]);
    raw.push(b'0');
    raw.extend(vec![b']'; 20000]);
    raw.push(b'}');
    fs::write(&file, &raw).unwrap();
    let restored = restore_history(&file, false).unwrap();
    assert!(restored.rows.is_empty());
    assert!(!restored.dnd);
    assert_eq!(restored.next_id, 1);
    assert!(!file.exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn lone_surrogate_row_does_not_discard_valid_neighbours() {
    let root = fixture("surrogate");
    let file = root.join("history.json");
    let bad = row(8).to_string().replace("Retained history", "\\uD800");
    let raw = format!("{{\"rows\":[{},{},{}]}}", row(7), bad, row(9));
    fs::write(&file, &raw).unwrap();
    let restored = restore_history(&file, false).unwrap();
    assert_eq!(
        restored.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![7, 9]
    );
    assert!(fs::read_dir(&root).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("history-invalid-")
    }));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn remote_images_are_never_restored() {
    let mut saved = row(7);
    saved["image"] = json!("https://invalid.test/x.png");
    saved["icon"] = json!("https://invalid.test/icon");
    let restored = restored_row(&saved).unwrap();
    assert!(restored.image.is_empty());
    assert_eq!(restored.icon, "application");
}
