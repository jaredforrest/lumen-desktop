use super::*;
#[test]
fn lock_fails_closed_without_socket() {
    unsafe {
        env::remove_var("SWAYSOCK");
    }
    assert_eq!(lock_snapshot(), json!({"known":false,"locked":true}));
}
#[test]
fn rejects_policy_changes() {
    assert!(handle(&json!({"action":"set","key":"locked","value":false})).is_err());
    assert!(handle(&json!({"action":"set","key":"idleSeconds","value":true})).is_err());
}
