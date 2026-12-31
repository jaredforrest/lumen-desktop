//! Replace unrelated provider seams only in disposable fixture copies.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Provider {
    filename: &'static str,
    needle: &'static str,
    kind: &'static str,
}
const PROVIDERS: [Provider; 2] = [
    Provider {
        filename: "VpnState.qml",
        needle: "\"lumen-vpn-control\"",
        kind: "vpn",
    },
    Provider {
        filename: "SystemState.qml",
        needle: "\"lumen-system-controls\"",
        kind: "system",
    },
];
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn payload(kind: &str) -> Result<Value> {
    match kind {
        "vpn" => Ok(
            json!({"mullvad":{"installed":false,"state":"unavailable","account":false},
            "tailscale":{"installed":false,"state":"unavailable","online":false,"peers":0,"exitNodes":[]}}),
        ),
        "system" => Ok(
            json!({"wifi":{"available":false,"networks":[]},"bluetoothRadios":{},"power":{"available":false}}),
        ),
        _ => Err("Unknown fixture provider".into()),
    }
}
fn serve(kind: &str, output: &Path, command: Option<&str>, input: &str) -> Result<String> {
    let request: Value = if kind == "vpn" {
        serde_json::from_str(input)?
    } else {
        json!({"action":command.unwrap_or("")})
    };
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(output.join(format!("{kind}-provider-requests.jsonl")))?;
    writeln!(log, "{}", request)?;
    if kind == "system"
        && request["action"] == "displays"
        && env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1")
    {
        return Ok(format!(
            "{}\n",
            json!({"displays":[{"bus":"review","name":"Studio Display","level":0.72,"maximum":100}]})
        ));
    }
    if request["action"] != "status" {
        return Err("Unexpected fixture provider action".into());
    }
    let data = if kind == "system" && env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") {
        json!({"wifi":{"available":true,"phase":"connected","connectivity":"full","name":"Studio Wi-Fi",
                    "networks":[{"name":"Studio Wi-Fi","connected":true,"signal":92}]},"bluetoothRadios":{},
                "power":{"available":true,"present":true,"percentage":82,"state":"discharging","secondsToEmpty":14400}})
    } else {
        payload(kind)?
    };
    Ok(format!("{data}\n"))
}
use calendar::{calendar, populated_calendar};
use isolation::isolate;
use review::{review_displays, review_settings};
fn main() -> Result<()> {
    let executable = env::current_exe()?;
    let invoked = PathBuf::from(env::args_os().next().ok_or("Missing argv0")?);
    let name = invoked
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    if name == "lumen-fixture-settings" || name == "lumen-nix-settings" {
        let path = PathBuf::from(
            env::var_os("LUMEN_REVIEW_SETTINGS").ok_or("Missing private settings path")?,
        );
        print!(
            "{}",
            review_settings(&path, &env::args().skip(1).collect::<Vec<_>>())?
        );
        return Ok(());
    }
    if requests::system_request(name, &invoked)? {
        return Ok(());
    }
    if requests::device_request(name)? {
        return Ok(());
    }
    if requests::helper(name, &invoked)? {
        return Ok(());
    }
    isolate_command(&executable)
}
mod calendar;
mod isolation;
mod requests;
mod review;
#[cfg(test)]
mod tests;

fn isolate_command(executable: &Path) -> Result<()> {
    let mut args = env::args().skip(1);
    if args.next().as_deref() != Some("isolate") {
        return Err("Usage: lumen-fixture-providers isolate SHELL OUTPUT".into());
    }
    let shell = PathBuf::from(args.next().ok_or("Missing shell")?);
    let output = PathBuf::from(args.next().ok_or("Missing output")?);
    if args.next().is_some() {
        return Err("Unexpected argument".into());
    }
    println!("{}", isolate(&shell, &output, executable)?);
    Ok(())
}
