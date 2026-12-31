use super::*;
#[test]
fn nested_redaction_and_clean_receipt() {
    let mut guard = ArtifactSecrets::new();
    guard.add("synthetic-long-sentinel".into()).unwrap();
    guard.add("synthetic-long".into()).unwrap();
    assert_eq!(
        guard.redact("synthetic-long-sentinel"),
        "[disposable credential redacted]"
    );
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("result.json"), b"{\"passed\":true}").unwrap();
    assert_eq!(guard.audit(dir.path()).unwrap(), 1);
}
#[test]
fn reflected_secrets_are_removed_and_fail_acceptance() {
    let mut guard = ArtifactSecrets::new();
    for value in [
        "synthetic-account@example.invalid",
        "synthetic-password-sentinel",
        "synthetic-session-sentinel",
        "synthetic-registration-sentinel",
    ] {
        guard.add(value.into()).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("failure.json");
    fs::write(
        &path,
        guard.values.iter().cloned().collect::<Vec<_>>().join(" "),
    )
    .unwrap();
    assert!(guard.audit(dir.path()).is_err());
    let text = fs::read_to_string(&path).unwrap();
    assert!(guard.values.iter().all(|value| !text.contains(value)));
    assert_eq!(guard.audit(dir.path()).unwrap(), 1);
}
#[test]
fn private_key_is_removed_and_symlink_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key.log");
    fs::write(
        &path,
        b"-----BEGIN PRIVATE KEY-----\nsynthetic material\n-----END PRIVATE KEY-----",
    )
    .unwrap();
    assert!(ArtifactSecrets::new().audit(dir.path()).is_err());
    assert!(
        !fs::read_to_string(&path)
            .unwrap()
            .contains("synthetic material")
    );
    std::os::unix::fs::symlink("/nonexistent", dir.path().join("link")).unwrap();
    assert!(ArtifactSecrets::new().audit(dir.path()).is_err());
}
#[test]
fn timeout_never_reflects_argument() {
    let exe = std::env::current_exe().unwrap();
    let result = run_cli(
        &exe,
        &[
            "--exact",
            "vault_artifacts::tests::sleep_helper",
            "--ignored",
            "--skip",
            "synthetic-secret",
        ],
        &[],
        Duration::from_millis(20),
    );
    let message = result.unwrap_err().to_string();
    assert!(message.contains("exceeded its deadline"));
    assert!(!message.contains("synthetic-secret"));
}
#[test]
#[ignore = "Child process of timeout_never_reflects_argument, held open past the test deadline"]
fn sleep_helper() {
    std::thread::sleep(Duration::from_secs(1));
}
