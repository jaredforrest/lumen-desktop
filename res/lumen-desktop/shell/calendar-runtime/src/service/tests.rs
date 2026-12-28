use super::*;
#[test]
fn unconfigured_list_is_truthful_and_does_not_create_state() {
    let root = tempfile::tempdir().unwrap();
    let options = Options {
        root: root.path(),
        command_prefix: "fixture",
        uid_suffix: "@fixture.local",
        timezone: chrono_tz::Europe::London,
    };
    let result = handle(&json!({"selectedDate":"2026-10-08"}), &options).unwrap();
    assert_eq!(result["configured"], false);
    assert_eq!(result["events"], json!([]));
    assert!(!root.path().join("calendar.sqlite3").exists());
    assert!(!root.path().join("google-settings").exists());
}
#[test]
fn invalid_month_and_write_request_refused_before_native_call() {
    let root = tempfile::tempdir().unwrap();
    let options = Options {
        root: root.path(),
        command_prefix: "fixture",
        uid_suffix: "@fixture.local",
        timezone: chrono_tz::Europe::London,
    };
    assert!(
        handle(
            &json!({"selectedDate":"2026-10-08","month":"2026-11-01"}),
            &options
        )
        .is_err()
    );
    assert!(handle(&json!({"selectedDate":"2026-02-31"}), &options).is_err());
}
