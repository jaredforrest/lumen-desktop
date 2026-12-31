use super::watch::transport_snapshot;
use super::*;
#[test]
fn snapshot_read_cannot_consume_pending_privacy_publication() {
    let root = env::temp_dir().join(format!(
        "lumen-notification-publication-{}",
        std::process::id()
    ));
    std::fs::create_dir(&root).unwrap();
    let timeout = env::split_paths(&env::var_os("PATH").unwrap())
        .map(|p| p.join("timeout"))
        .find(|p| p.is_file())
        .unwrap();
    let output = Command::new(timeout)
        .arg("5s")
        .arg(env::current_exe().unwrap())
        .args([
            "--exact",
            "tests::snapshot_publication_child",
            "--ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("LUMEN_NOTIFICATION_PUBLICATION_TEST_ROOT", &root)
        .env(
            "LUMEN_NIX_SETTINGS_BIN",
            root.join("intentionally-unavailable-settings"),
        )
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{} stdout={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
#[test]
#[ignore = "Run by snapshot_read_cannot_consume_pending_privacy_publication with an isolated environment"]
fn snapshot_publication_child() {
    // Run in a separate environment with no compositor, account or settings
    // provider. Provider loss deterministically switches always to never
    // inside the actual Snapshot read, before the next periodic tick.
    let root = PathBuf::from(env::var_os("LUMEN_NOTIFICATION_PUBLICATION_TEST_ROOT").unwrap());
    let core = Core::new(root.join("state"), BTreeMap::new(), false).unwrap();
    let mut state = ServiceState::new(
        core,
        &json!({"notifications":{"preview":"always","policies":{}}}),
    )
    .unwrap();
    state.preferences_checked = monotonic();
    assert!(!state.tick().unwrap().changed);
    let snapshot = state.snapshot();
    assert_eq!(snapshot["preview"], "never");
    assert_eq!(snapshot["previewsVisible"], false);
    assert!(
        state.tick().unwrap().changed,
        "Snapshot consumed privacy update without publishing it to existing watchers"
    );
    state.snapshot();
    assert!(
        !state.tick().unwrap().changed,
        "unchanged preferences must not publish indefinitely"
    );
}
#[test]
fn transport_rejects_replay_and_owner_change() {
    let mut owner = None;
    let mut revision = 0;
    let frame = |instance: &str, revision: u64| {
        json!({"instance":instance,"revision":revision}).to_string()
    };
    assert!(
        transport_snapshot(&frame(&"a".repeat(32), 7), &mut owner, &mut revision, "2").is_some()
    );
    assert!(
        transport_snapshot(&frame(&"a".repeat(32), 6), &mut owner, &mut revision, "2").is_none()
    );
    assert!(
        transport_snapshot(&frame(&"b".repeat(32), 8), &mut owner, &mut revision, "2").is_none()
    );
    assert!(
        transport_snapshot(&frame(&"a".repeat(32), 8), &mut owner, &mut revision, "2").is_some()
    );
    assert!(transport_snapshot(&frame("invalid", 9), &mut owner, &mut revision, "2").is_none());
}
#[test]
fn command_authority_rejects_expired_and_wrong_instance() {
    assert!(
        authority(
            &json!({"action":"seen","instance":"wrong","expires":boot_time_ms()+500}),
            "correct"
        )
        .is_err()
    );
    assert!(
        authority(
            &json!({"action":"seen","instance":"correct","expires":1}),
            "correct"
        )
        .is_err()
    );
    assert!(authority(&json!({"action":"dismiss","id":true}), "correct").is_err());
}
#[test]
fn inline_image_hint_writes_private_png() {
    let root = env::temp_dir().join(format!("notification-image-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let pixels = vec![255_u8, 0, 0, 255];
    let structure: Structure<'_> = (1_i32, 1_i32, 4_i32, true, 8_i32, 4_i32, pixels).into();
    let value = OwnedValue::try_from(DbusValue::new(structure)).unwrap();
    let hints = HashMap::from([("image-data".into(), value)]);
    let image = inline_image(&hints, &root, 7).unwrap();
    assert!(image.starts_with("file://"));
    let file = std::fs::read_dir(&root)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(&std::fs::read(&file).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    std::fs::remove_dir_all(root).unwrap();
}
