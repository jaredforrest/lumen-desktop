use lumen_spaces::{Policy, Result, groups, membership, transfer, windows as membership_windows};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::{self, BufRead};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::PathBuf;
use std::process::Command;

#[path = "overview/migration.rs"]
mod migration;
#[path = "overview/source.rs"]
mod source;
use source::transfer_source;
#[cfg(test)]
use source::unassigned_members;
fn run(args: &[&str]) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("4s")
        .arg("swaymsg")
        .arg("-r")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        if let Ok(reply) = serde_json::from_slice::<Value>(&output.stdout) {
            if let Some(message) = reply
                .as_array()
                .filter(|v| v.len() == 1)
                .and_then(|v| v[0]["error"].as_str())
                .filter(|s| {
                    s.starts_with("LST_REJECTED:")
                        && s.len() <= 256
                        && !s.chars().any(char::is_control)
                })
            {
                return Err(format!(
                    "{}. Refresh before trying again.",
                    message.trim_start_matches("LST_REJECTED:").trim()
                ));
            }
        }
        return Err("The window manager did not return a valid response".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
fn membership_command(operation: &str) -> Result<lumen_spaces::projection::CommandOutcome> {
    if !operation.starts_with("lumen_projection ") {
        checked(operation)?;
        return Ok(lumen_spaces::projection::CommandOutcome::Applied);
    }
    let output = Command::new("timeout")
        .arg("5s")
        .arg("swaymsg")
        .arg("-r")
        .arg(operation)
        .output()
        .map_err(|e| e.to_string())?;
    lumen_spaces::projection::checked_reply(output.status.code(), &output.stdout)
}
fn checked(command: &str) -> Result<()> {
    let reply = run(&[command])?;
    if !reply
        .as_array()
        .is_some_and(|items| !items.is_empty() && items.iter().all(|item| item["success"] == true))
    {
        return Err("The window manager rejected this action".into());
    }
    Ok(())
}
fn endpoint() -> Result<String> {
    let path = PathBuf::from(env::var_os("SWAYSOCK").ok_or("No compositor endpoint")?);
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    // SAFETY: getuid takes no arguments and returns the real UID for the overview socket check.
    if !metadata.file_type().is_socket() || metadata.uid() != unsafe { libc::getuid() } {
        return Err("Compositor endpoint is not an owned socket".into());
    }
    let time = metadata.ctime() as i128 * 1_000_000_000 + metadata.ctime_nsec() as i128;
    Ok(format!(
        "{:x}",
        Sha256::digest(format!("{}:{}:{time}", metadata.dev(), metadata.ino()).as_bytes())
    )[..24]
        .to_owned())
}
fn check_epoch(data: &Value, expected: &str) -> Result<()> {
    if data["sessionEpoch"] != expected || endpoint()? != expected {
        return Err("The desktop session changed; refresh and try again".into());
    }
    Ok(())
}
fn policy_path() -> PathBuf {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        })
        .join("lumen-desktop/spaces.json")
}
fn activate_desktop(desktop: &Value) -> Result<()> {
    let output = desktop["output"].as_str().ok_or("Invalid desktop output")?;
    let name = desktop["name"].as_str().ok_or("Invalid desktop name")?;
    checked(&format!(
        "focus output {}; workspace {}; move workspace to output {}",
        json!(output),
        json!(name),
        json!(output)
    ))
}
#[path = "overview/desktop.rs"]
mod desktop;
#[path = "overview/dispatch.rs"]
mod dispatch;
#[path = "overview/remove.rs"]
mod remove;
#[path = "overview/snapshot.rs"]
mod snapshot;
#[path = "overview/window.rs"]
mod window;
use dispatch::handle;
use snapshot::snapshot;
fn main() {
    let stdin = io::stdin();
    let mut line = String::new();
    let result = (|| -> Result<Value> {
        stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let input: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        handle(&input)
    })();
    println!("{}", result.unwrap_or_else(|error| json!({"error":error})));
}

#[cfg(test)]
mod transfer_assignment_tests {
    use super::*;
    #[test]
    fn different_application_child_assignment_blocks_whole_family() {
        let members = vec![
            json!({"app_id":"org.example.Editor","shell":"xdg_shell"}),
            json!({"app_id":"org.example.Utility","shell":"xdg_shell"}),
        ];
        assert!(unassigned_members(&members, &json!({})).is_ok());
        for (kind, target) in [
            ("all", Value::Null),
            ("desktop", json!("desktop-id")),
            ("display", json!("display-id")),
        ] {
            assert!(
                unassigned_members(
                    &members,
                    &json!({"wayland:org.example.Utility":{"kind":kind,"target_id":target}})
                )
                .is_err()
            );
        }
        assert!(
            unassigned_members(
                &members,
                &json!({"wayland:org.example.Utility":{"kind":"none","target_id":null}})
            )
            .is_ok()
        );
        for malformed in [
            Value::Null,
            json!({}),
            json!({"kind":123,"target_id":null}),
            json!({"kind":"none"}),
            json!({"kind":"none","target_id":"unexpected"}),
            json!({"kind":"all_desktops","target_id":null}),
            json!({"kind":"none","target_id":null,"extra":true}),
        ] {
            assert!(
                unassigned_members(&members, &json!({"wayland:org.example.Utility":malformed}))
                    .is_err()
            );
        }
        assert!(unassigned_members(&[json!({})], &json!({})).is_err());
    }
}
