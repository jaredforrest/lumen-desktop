//! Bitwarden owns enrolled Wi-Fi passwords; NetworkManager is the offline cache.
//! Only explicitly marked Wi-Fi entries are read. No secrets leave process pipes.
use super::{Result, Value, json};
use std::{
    env, fs,
    io::Write,
    os::{
        fd::AsRawFd,
        unix::fs::{OpenOptionsExt, PermissionsExt},
    },
    path::PathBuf,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
const FOLDER: &str = "Wi-Fi";
const MARKER: &str = "lumen.wifi.v1:";

fn command(program: &str, args: &[&str], input: Option<&str>) -> Result<String> {
    let mut child = Command::new("timeout")
        .arg("45")
        .arg(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Wi-Fi password service is unavailable")?;
    if let Some(input) = input {
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input.as_bytes())
                .map_err(|_| "Unable to send credentials privately")?;
        }
    }
    drop(child.stdin.take());
    let output = child
        .wait_with_output()
        .map_err(|_| "Wi-Fi password service did not finish")?;
    if !output.status.success() {
        return Err("Wi-Fi password sync failed. Check vault unlock, internet access and network permissions; cached \
            connections remain available.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
fn nm(args: &[&str]) -> Result<String> {
    command("nmcli", args, None)
}
fn unlocked() -> bool {
    Command::new("timeout")
        .args(["2", "rbw", "unlocked"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
mod journal;
pub use journal::status;
use journal::{directory, report};
fn name(ssid: &str, key: &str) -> String {
    format!("Wi-Fi — {ssid} [{key}]")
}
fn valid(ssid: &str, key: &str, password: &str) -> bool {
    !ssid.is_empty()
        && ssid.len() <= 32
        && !ssid.chars().any(char::is_control)
        && !password.chars().any(char::is_control)
        && password.trim() == password
        && match key {
            "wpa-psk" => {
                (8..=63).contains(&password.len())
                    || (password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit()))
            }
            "sae" => !password.is_empty() && password.len() <= 256,
            _ => false,
        }
}

mod records;
use records::{Entry, add, cache, create_cache, entries, profiles};
fn sync_inner() -> Result<Value> {
    command("rbw", &["sync"], None)?;
    let mut vault = entries()?;
    let local = profiles()?;
    let mut uploaded = 0;
    let mut cached = 0;
    // Validate every enrolled vault entry before changing any cache.
    for profile in &local {
        if let Some(entry) = vault
            .iter()
            .find(|e| e.ssid == profile.ssid && e.key == profile.key)
        {
            if entry.password != profile.password {
                cache(profile, &entry.password)?;
                cached += 1;
            }
        } else if valid(&profile.ssid, &profile.key, &profile.password) {
            // Never overwrite an existing vault password with a local value.
            let entry = Entry {
                ssid: profile.ssid.clone(),
                key: profile.key.clone(),
                password: profile.password.clone(),
            };
            add(&entry)?;
            vault.push(entry);
            uploaded += 1;
        }
    }
    for entry in &vault {
        if local
            .iter()
            .any(|p| p.ssid == entry.ssid && p.key == entry.key)
        {
            continue;
        }
        create_cache(entry)?;
        cached += 1;
    }
    command("rbw", &["sync"], None)?;
    report(
        "synced",
        "Wi-Fi passwords synced with Bitwarden",
        uploaded,
        cached,
    )
}
pub fn sync() -> Result<Value> {
    fs::write(directory()?.join("enabled"), "1\n")
        .map_err(|_| "Unable to enable Wi-Fi password sync")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory()?.join("sync.lock"))
        .map_err(|_| "Unable to lock Wi-Fi sync")?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Ok(json!({"state":"busy","message":"Wi-Fi sync is already running"}));
    }
    if !unlocked() {
        return report(
            "locked",
            "Unlock Bitwarden to sync. Saved Wi-Fi works offline.",
            0,
            0,
        );
    }
    match sync_inner() {
        Ok(value) => Ok(value),
        Err(message) => {
            let _ = report("error", &message, 0, 0);
            Err(message)
        }
    }
}
pub fn credential(ssid: &str, security: &str) -> Result<Option<String>> {
    if !directory().is_ok_and(|p| p.join("enabled").exists()) || !unlocked() {
        return Ok(None);
    }
    let family = if security.contains("WPA3") && !security.contains("WPA2") {
        "sae"
    } else {
        "wpa-psk"
    };
    Ok(entries()?
        .into_iter()
        .find(|e| e.ssid == ssid && e.key == family)
        .map(|e| e.password))
}

mod integration;
pub use integration::{login, schedule, unlock};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credential_identity_and_validation() {
        assert!(valid("Cafe: Upstairs", "wpa-psk", "correct horse battery"));
        assert!(!valid("Cafe\nquit", "wpa-psk", "password123"));
        assert!(!valid("Cafe", "wpa-psk", "pw\nsave persistent"));
        assert!(!valid("Cafe", "wpa-eap", "password123"));
        assert!(!valid("Cafe", "wpa-psk", "short"));
        assert!(!valid("Cafe", "wpa-psk", " leading space"));
        assert!(!valid("Cafe", "wpa-psk", "trailing space "));
        assert_ne!(name("Cafe", "sae"), name("Cafe", "wpa-psk"));
    }
}
