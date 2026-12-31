use super::{
    BufRead, BufReader, Command, Read, Result, Stdio, Value, Write, json, status, valid_bssid,
};
pub(super) fn action(args: &[&str], password: Option<&str>) -> Result<Value> {
    let mut child = Command::new("timeout")
        .args(["40", "nmcli", "--colors", "no", "--wait", "30"])
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Unable to start Wi-Fi control")?;
    if let Some(password) = password {
        if let Some(mut input) = child.stdin.take() {
            let _ = writeln!(input, "{password}");
        }
    } else {
        drop(child.stdin.take());
    }
    let status = child.wait().map_err(|_| "Wi-Fi request did not finish")?;
    if !status.success() {
        return Err("Could not connect or complete the request. Check the password, signal and network permissions, \
            then try again.".into());
    }
    Ok(json!({"ok":true}))
}

pub(super) fn connect(id: Option<&str>, interface: &str) -> Result<Value> {
    let id = id
        .filter(|id| valid_bssid(id))
        .ok_or("Select an available network")?;
    let current = status()?;
    let network = current["networks"]
        .as_array()
        .and_then(|rows| rows.iter().find(|n| n["id"] == id))
        .ok_or("This network is no longer in range. Refresh and try again.")?;
    if network["enterprise"] == true {
        return Err(
            "This network needs enterprise sign-in. Open Advanced Wi-Fi Settings to configure it."
                .into(),
        );
    }
    // A bounded, single JSON line from the UI; it is never included in errors.
    let mut input = String::new();
    BufReader::new(std::io::stdin().take(4097))
        .read_line(&mut input)
        .map_err(|_| "Unable to read password")?;
    if input.len() > 4096 {
        return Err("Password is too long".into());
    }
    let request: Value = serde_json::from_str(&input).unwrap_or(json!({}));
    let entered = request["password"].as_str().unwrap_or("");
    let stored = crate::wifi_vault::credential(
        network["name"].as_str().unwrap_or(""),
        network["security"].as_str().unwrap_or(""),
    )?;
    if stored
        .as_deref()
        .is_some_and(|password| !entered.is_empty() && entered != password)
    {
        return Err("Bitwarden has a different password for this network. Update it in Bitwarden and sync, or leave the \
            password blank to use the vault value.".into());
    }
    let password = stored.as_deref().unwrap_or(entered);
    if password.contains(['\n', '\r', '\0']) {
        return Err("Invalid Wi-Fi password".into());
    }
    let result = if password.is_empty() {
        action(
            &["device", "wifi", "connect", id, "ifname", interface],
            None,
        )
    } else {
        action(
            &[
                "--ask", "device", "wifi", "connect", id, "ifname", interface,
            ],
            Some(password),
        )
    }?;
    // A successful connection stays successful when the vault is locked/offline.
    // Its NetworkManager profile is the retry queue; no extra plaintext copy.
    crate::wifi_vault::schedule();
    Ok(result)
}
