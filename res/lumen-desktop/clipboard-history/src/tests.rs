use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixture() -> (PathBuf, History, Arc<AtomicU64>) {
    let root = std::env::temp_dir().join(format!(
        "lumen-clipboard-test-{}-{}",
        std::process::id(),
        random_id().unwrap()
    ));
    fs::create_dir(&root).unwrap();
    let clock = Arc::new(AtomicU64::new(100));
    let current = clock.clone();
    let history = History::new(
        root.join("runtime"),
        root.join("state"),
        RetentionPolicy { max_items: 2, seconds: 60 },
        Arc::new(move || current.load(Ordering::SeqCst) as f64),
        Arc::new(|| 123.0),
    )
    .unwrap();
    (root, history, clock)
}

#[test]
fn consent_expiry_clear_and_epoch_fence() {
    let (root, history, clock) = fixture();
    assert_eq!(
        history
            .ingest(Some("before consent"), false, None, None)
            .unwrap()["recorded"],
        false
    );
    history.set_enabled(true).unwrap();
    let epoch = history.barrier().unwrap()["epoch"]
        .as_str()
        .unwrap()
        .to_owned();
    check_initial_capture(&history, &epoch);
    clock.store(101, Ordering::SeqCst);
    history.clear().unwrap();
    assert_eq!(
        history
            .ingest(Some("old"), false, Some(100.0), None)
            .unwrap()["recorded"],
        false
    );
    assert_eq!(
        history
            .ingest(Some("old observer"), false, Some(101.0), Some(&epoch))
            .unwrap()["recorded"],
        false
    );
    assert_eq!(
        history
            .ingest(Some("new"), false, Some(101.0), None)
            .unwrap()["recorded"],
        true
    );
    clock.store(162, Ordering::SeqCst);
    assert!(
        history.list("").unwrap()["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    history.prune().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&history.data).unwrap()).unwrap(),
        json!([])
    );
    history.set_enabled(false).unwrap();
    assert!(!history.consent.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bounded_copy_and_private_storage() {
    let (root, history, _clock) = fixture();
    history.set_enabled(true).unwrap();
    for text in ["one", "two", "three"] {
        history.ingest(Some(text), false, None, None).unwrap();
    }
    assert_eq!(
        history.list("").unwrap()["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(history.list("THR").unwrap()["entries"][0]["text"], "three");
    let id = history.list("").unwrap()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut copied = String::new();
    history
        .copy(&id, |text| {
            copied = text.to_owned();
            Ok(())
        })
        .unwrap();
    assert_eq!(copied, "three");
    assert_eq!(fs::metadata(&history.data).unwrap().mode() & 0o777, 0o600);
    assert_eq!(
        fs::metadata(&history.runtime).unwrap().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read_dir(&history.state).unwrap().count(), 1);
    assert_eq!(
        history
            .ingest(Some(&"x".repeat(MAX_BYTES + 1)), false, None, None)
            .unwrap()["recorded"],
        false
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_and_linked_storage_fail_closed() {
    let (root, history, _clock) = fixture();
    history.set_enabled(true).unwrap();
    history.ingest(Some("original"), false, None, None).unwrap();
    fs::write(&history.data, b"[{}]").unwrap();
    assert!(history.list("").is_err());
    fs::remove_file(&history.data).unwrap();
    let outside = root.join("outside");
    fs::write(&outside, b"unrelated").unwrap();
    std::os::unix::fs::symlink(&outside, &history.data).unwrap();
    assert!(history.list("").is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"unrelated");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn malformed_consent_and_stale_copy_fail_closed() {
    let (root, history, clock) = fixture();
    for contents in [
        "",
        "{}",
        "{\"version\":1,\"enabled\":false}",
        "{\"version\":2,\"enabled\":true}",
        "not json",
    ] {
        fs::write(&history.consent, contents).unwrap();
        assert!(!history.enabled());
        assert_eq!(
            history.ingest(Some("private"), false, None, None).unwrap()["recorded"],
            false
        );
    }
    fs::remove_file(&history.consent).unwrap();
    let outside = root.join("unrelated");
    fs::write(&outside, b"{\"version\":1,\"enabled\":true}").unwrap();
    std::os::unix::fs::symlink(&outside, &history.consent).unwrap();
    assert!(!history.enabled());
    fs::remove_file(&history.consent).unwrap();
    history.set_enabled(true).unwrap();
    history.ingest(Some("item"), false, None, None).unwrap();
    let id = history.list("").unwrap()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    clock.store(161, Ordering::SeqCst);
    assert!(
        history
            .copy(&id, |_| panic!("expired item copied"))
            .is_err()
    );
    fs::remove_dir_all(root).unwrap();
}

fn check_initial_capture(history: &History, epoch: &str) {
    assert_eq!(
        history.ingest(Some("sensitive"), true, None, None).unwrap()["recorded"],
        false
    );
    assert_eq!(
        history
            .ingest(Some("one"), false, Some(100.0), Some(epoch))
            .unwrap()["recorded"],
        true
    );
    assert_eq!(
        history.ingest(Some("one"), false, None, None).unwrap()["recorded"],
        false
    );
    assert_eq!(
        history.list("").unwrap()["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
