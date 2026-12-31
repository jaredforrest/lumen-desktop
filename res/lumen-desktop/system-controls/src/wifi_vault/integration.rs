use super::{Command, Result, Stdio, Value, command, directory, env, json, sync, unlocked};
pub fn schedule() {
    if directory().is_ok_and(|p| p.join("enabled").exists()) {
        let _ = Command::new("systemctl")
            .args([
                "--user",
                "start",
                "--no-block",
                "lumen-wifi-vault-sync.service",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
pub fn unlock() -> Result<Value> {
    let exe = env::current_exe().map_err(|_| "Unable to open vault unlock")?;
    // Detach the terminal from the short-lived menu helper. Keep the vault agent
    // alive when the terminal closes so subsequent background sync can use it.
    let mut launcher = Command::new("systemd-run");
    launcher.args(["--user", "--collect", "--property=KillMode=process"]);
    for key in ["PATH", "WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK"] {
        if let Ok(value) = env::var(key) {
            launcher.arg(format!("--setenv={key}={value}"));
        }
    }
    let result = launcher
        .arg("foot")
        .args([
            "--app-id=lumen-vault-unlock",
            "--title=Unlock Bitwarden for Wi-Fi sync",
        ])
        .arg(exe)
        .arg("wifi-vault-login")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "Unable to open vault unlock")?;
    if !result.success() {
        return Err("Unable to open vault unlock".into());
    }
    Ok(json!({"ok":true}))
}
pub fn login() -> Result<Value> {
    // A pre-existing unpatched agent cannot handle the verification prompt.
    // Replace it only when locked, without interrupting an unlocked vault.
    if !unlocked() {
        let _ = command("rbw", &["stop-agent"], None);
    }
    let ok = Command::new("rbw")
        .arg("unlock")
        .status()
        .map_err(|_| "Bitwarden is unavailable")?;
    if !ok.success() {
        return Err("Vault unlock was cancelled. Saved Wi-Fi remains available.".into());
    }
    sync()
}
