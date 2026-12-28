use super::*;
#[test]
fn unrelated_frames_cannot_ack_request() {
    let root = tempfile::tempdir().unwrap();
    let mut control = Control::start(
        &[
            std::env::current_exe().unwrap().display().to_string(),
            "--help".into(),
        ],
        &root.path().join("stderr"),
        None,
    )
    .unwrap();
    control.serial = 1;
    assert_eq!(
        control
            .accept_frame(br#"{"jsonrpc":"2.0","method":"progress"}"#, "one")
            .unwrap(),
        None
    );
    assert_eq!(
        control
            .accept_frame(br#"{"jsonrpc":"2.0","id":11,"result":"unrelated"}"#, "one")
            .unwrap(),
        None
    );
    assert_eq!(
        control
            .accept_frame(
                br#"{"jsonrpc":"2.0","id":1,"result":{"answer":"one"}}"#,
                "one"
            )
            .unwrap(),
        Some(json!({"answer":"one"}))
    );
    assert_eq!(control.frames.len(), 3);
}
#[test]
fn error_reply_fails_without_retry() {
    let root = tempfile::tempdir().unwrap();
    let mut control = Control::start(
        &[
            std::env::current_exe().unwrap().display().to_string(),
            "--help".into(),
        ],
        &root.path().join("stderr"),
        None,
    )
    .unwrap();
    control.serial = 1;
    assert!(
        control
            .accept_frame(
                br#"{"jsonrpc":"2.0","id":1,"error":{"code":-1}}"#,
                "mutation"
            )
            .is_err()
    );
    assert_eq!(control.serial, 1);
}
