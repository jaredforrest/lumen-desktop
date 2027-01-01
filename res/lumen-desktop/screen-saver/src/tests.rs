use super::*;
#[test]
fn lock_fails_closed_without_socket() {
    let snapshot = lock::snapshot(Err(env::VarError::NotPresent));
    assert_eq!(snapshot, json!({"known":false,"locked":true}));
}
#[test]
fn rejects_policy_changes() {
    assert!(handle(&json!({"action":"set","key":"locked","value":false})).is_err());
    assert!(handle(&json!({"action":"set","key":"idleSeconds","value":true})).is_err());
}
