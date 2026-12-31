use super::{BTreeMap, Command, Result, Value, env};
pub(super) fn read_settings() -> Result<Value> {
    let binary = env::var("LUMEN_NIX_SETTINGS_BIN").unwrap_or_else(|_| "lumen-nix-settings".into());
    let output = Command::new(binary)
        .arg("read")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
pub(super) fn set_settings(value: Value) -> Result<Value> {
    let binary = env::var("LUMEN_NIX_SETTINGS_BIN").unwrap_or_else(|_| "lumen-nix-settings".into());
    let output = Command::new(binary)
        .args(["set", "notifications", &value.to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
pub(super) fn policies(settings: &Value) -> Result<BTreeMap<String, String>> {
    settings["notifications"]["policies"]
        .as_object()
        .ok_or("Missing notification policies")?
        .iter()
        .map(|(app, policy)| {
            Ok((
                app.clone(),
                policy.as_str().ok_or("Invalid policy")?.to_owned(),
            ))
        })
        .collect()
}
