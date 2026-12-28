use super::*;
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("source.document");
    fs::write(&file, b"original source").unwrap();
    (root, file)
}
fn open(path: &Path, key: Option<&str>) -> Store {
    Store::open(path, "test", key, true).unwrap().unwrap()
}
#[test]
fn full_document_reopen_and_reused_store_preserve_source() {
    let (_root, path) = fixture();
    let mut store = open(&path, None);
    let doc = json!({"cells":[{"formula":"=A1","media":[0,255,17]}],"notes":"Retained"});
    let id = store
        .capture(doc.clone(), "Original", "one item", None)
        .unwrap();
    store
        .capture(json!({"later":true}), "Later", "two items", None)
        .unwrap();
    drop(store);
    let store = open(&path, None);
    assert_eq!(store.version(&id).unwrap(), doc);
    assert_eq!(store.rows().as_array().unwrap().len(), 2);
    assert_eq!(fs::read(&path).unwrap(), b"original source");
    assert!(store.version("missing").is_err());
}
#[test]
fn whole_archive_encryption_wrong_key_tamper_and_protection_retention() {
    let (_root, path) = fixture();
    let mut store = open(&path, None);
    let id = store
        .capture(
            json!({"secret":"Prior plaintext content"}),
            "Prior label",
            "one",
            None,
        )
        .unwrap();
    store
        .capture(
            json!({"protected":true}),
            "Protected label",
            "two",
            Some("Synthetic archive password"),
        )
        .unwrap();
    let file = store.path.join("archive");
    let bytes = fs::read(&file).unwrap();
    assert!(bytes.starts_with(MAGIC));
    assert!(!bytes.windows(11).any(|part| part == b"Prior label"));
    drop(store);
    assert!(Store::open(&path, "test", None, false).is_err());
    assert!(Store::open(&path, "test", Some("wrong"), false).is_err());
    let mut store = open(&path, Some("Synthetic archive password"));
    assert_eq!(
        store.version(&id).unwrap()["secret"],
        "Prior plaintext content"
    );
    store
        .capture(json!({"later":true}), "Later", "three", None)
        .unwrap();
    assert!(store.protected());
    drop(store);
    let mut bytes = fs::read(&file).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&file, bytes).unwrap();
    assert!(Store::open(&path, "test", Some("Synthetic archive password"), false).is_err());
}
#[test]
fn schema_provider_ids_alias_permissions_and_busy_archive_refuse() {
    let (root, path) = fixture();
    let mut store = open(&path, None);
    store.capture(json!({}), "Original", "one", None).unwrap();
    assert!(Store::open(&path, "test", None, false).is_err());
    let dir = store.path.clone();
    drop(store);
    assert!(Store::open(&path, "other", None, false).is_err());
    let alias = root.path().join("alias");
    std::os::unix::fs::symlink(&path, &alias).unwrap();
    assert!(Store::open(&alias, "test", None, false).is_err());
    let file = dir.join("archive");
    let saved = fs::read(&file).unwrap();
    let mut invalid: Value = serde_json::from_slice(&saved).unwrap();
    invalid["versions"][0]["id"] = json!("");
    fs::write(&file, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(Store::open(&path, "test", None, false).is_err());
    fs::write(&file, &saved).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(Store::open(&path, "test", None, false).is_err());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(Store::open(&path, "test", None, false).is_ok());
}
#[test]
fn changed_archive_and_retargeted_directory_are_not_overwritten() {
    let (root, path) = fixture();
    let mut store = open(&path, None);
    store.capture(json!({}), "Original", "one", None).unwrap();
    let archive = store.path.join("archive");
    fs::write(&archive, b"foreign changed entry").unwrap();
    assert!(store.capture(json!({}), "Later", "two", None).is_err());
    assert_eq!(fs::read(&archive).unwrap(), b"foreign changed entry");
    drop(store);
    fs::remove_file(&archive).unwrap();
    let mut store = open(&path, None);
    let moved = root.path().join("moved");
    fs::rename(&store.path, &moved).unwrap();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&store.path)
        .unwrap();
    assert!(store.capture(json!({}), "Later", "one", None).is_err());
    assert!(!store.path.join("archive").exists() && !moved.join("archive").exists());
}
#[test]
fn count_and_byte_eviction_and_oversized_failure_are_transactional() {
    let (_root, path) = fixture();
    let mut store = open(&path, None);
    let first = store.capture(json!({"i":0}), "First", "one", None).unwrap();
    for i in 1..=20 {
        store.capture(json!({"i":i}), "Later", "one", None).unwrap();
    }
    assert_eq!(store.rows().as_array().unwrap().len(), 20);
    assert!(store.version(&first).is_err());
    let large = json!({"text":"x".repeat(17*1024*1024)});
    store
        .capture(large.clone(), "Large one", "one", None)
        .unwrap();
    store.capture(large, "Large two", "one", None).unwrap();
    assert_eq!(store.rows().as_array().unwrap().len(), 1);
    let saved = fs::read(store.path.join("archive")).unwrap();
    let rows = store.rows();
    assert!(
        store
            .capture(
                json!({"text":"X".repeat(MAX_BYTES)}),
                "Oversized",
                "one",
                None
            )
            .unwrap_err()
            .contains("one snapshot exceeds")
    );
    assert_eq!(store.rows(), rows);
    assert_eq!(fs::read(store.path.join("archive")).unwrap(), saved);
    assert_eq!(fs::read(&path).unwrap(), b"original source");
}
