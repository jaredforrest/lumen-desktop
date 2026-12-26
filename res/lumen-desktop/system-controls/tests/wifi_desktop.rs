#![cfg(feature = "desktop-vault")]
use std::process::Command;

#[test]
fn desktop_actions_never_fall_back_to_an_external_vault() {
    for action in ["status", "retry", "login", "sync", "unlock"] {
        let run = Command::new(env!("CARGO_BIN_EXE_lumen-system-controls"))
            .env_clear()
            .env("PATH", "/nonexistent")
            .arg(format!("wifi-vault-{action}"))
            .output()
            .unwrap();
        if matches!(action, "status" | "retry") {
            assert!(run.status.success());
            let data: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
            assert_eq!(data["state"], "desktop");
            assert_eq!(data["executable"], env!("LUMEN_DESKTOP_VAULT"));
        } else {
            assert!(!run.status.success());
        }
    }
}
