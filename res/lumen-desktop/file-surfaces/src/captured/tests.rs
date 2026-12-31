use super::application::application_facts;
use super::launch::uri;
use super::*;
use std::os::unix::fs::symlink;

#[test]
fn wire_facts_accept_exact_high_identities_only() {
    let facts = Facts([u64::MAX as i128, 9, 0o100600, 1, -1, 10]);
    assert_eq!(
        Facts::parse(&serde_json::json!(facts.wire())).unwrap(),
        facts
    );
    for invalid in [
        serde_json::json!(["01", "2", "3", "4", "5", "6"]),
        serde_json::json!(["-0", "2", "3", "4", "5", "6"]),
        serde_json::json!(["18446744073709551616", "2", "3", "4", "5", "6"]),
    ] {
        assert_eq!(
            Facts::parse(&invalid).unwrap_err().reason,
            "invalid_request"
        );
    }
}

#[test]
fn selection_rejects_symlink_replacement_and_retirement() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("file");
    let link = root.path().join("link");
    fs::write(&file, "first").unwrap();
    symlink(&file, &link).unwrap();
    let captured = Captured::new().unwrap();
    assert_eq!(
        captured.capture(&link, None, None).unwrap_err().reason,
        "unsupported"
    );
    let key = captured
        .capture(&file, Some(Facts::read(&file).unwrap()), None)
        .unwrap();
    assert_eq!(captured.selected(&key).unwrap().path, file);
    fs::write(&file, "replacement").unwrap();
    assert_eq!(
        captured.selected(&key).unwrap_err().reason,
        "source_changed"
    );
    captured.retire(&[key.clone()]);
    assert_eq!(
        captured.selected(&key).unwrap_err().reason,
        "source_changed"
    );
}

#[test]
fn application_registration_tracks_link_and_target_identity() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("target.desktop");
    let replacement = root.path().join("replacement.desktop");
    let registration = root.path().join("registration.desktop");
    fs::write(&target, "[Desktop Entry]\nName=Fixture\n").unwrap();
    symlink(&target, &registration).unwrap();
    let prior = application_facts(&registration).unwrap();
    fs::write(&replacement, "[Desktop Entry]\nName=Changed\n").unwrap();
    fs::rename(&replacement, &target).unwrap();
    assert_ne!(application_facts(&registration).unwrap(), prior);
}

#[test]
fn file_uri_encodes_unusual_names_without_shell_interpretation() {
    assert_eq!(uri(Path::new("/tmp/a # $b")), "file:///tmp/a%20%23%20%24b");
}

#[test]
fn poisoned_selection_store_rejects_access_and_allows_shutdown() {
    let captured = Captured::new().unwrap();
    let failure = std::panic::catch_unwind(|| {
        let _guard = captured.entries.lock();
        panic!("interrupted selection update");
    });
    assert!(failure.is_err());
    assert!(matches!(
        captured.selected("missing"),
        Err(Unavailable { reason: "provider_failure", .. })
    ));
    captured.retire(&["missing".into()]);
}
