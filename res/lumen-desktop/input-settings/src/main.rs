//! Exact-device compositor input preferences with durable Nix settings.
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::OpenOptions;
use std::io::{BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;
const MAGIC: &[u8; 6] = b"i3-ipc";

#[derive(Clone, Copy)]
struct Field {
    key: &'static str,
    label: &'static str,
    kind: &'static str,
    min: f64,
    max: f64,
    step: f64,
    types: &'static [&'static str],
    source: &'static str,
}
mod controls;
use controls::{FIELDS, field, valid};
mod device;
mod edit;
mod ipc;
use device::{
    apply_value, confirmed, current_value, devices, exact_device, object, rows, snapshot, values,
};
use edit::handle;
use ipc::{connect, ipc, response, send};
fn settings(args: &[&str]) -> Result<Value> {
    let output = Command::new("lumen-nix-settings")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let message = serde_json::from_slice::<Value>(&output.stdout)
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| String::from_utf8_lossy(&output.stderr).trim().to_owned());
        return Err(if message.is_empty() {
            "Nix settings update failed".into()
        } else {
            message
        });
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
fn saved() -> Result<Value> {
    Ok(settings(&["read"])?["inputs"].clone())
}
fn save(value: &Value) -> Result<()> {
    settings(&["set", "inputs", &value.to_string()]).map(|_| ())
}

fn runtime() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?,
    ))
}
fn restore_saved() -> Result<()> {
    let current = devices()?;
    for record in object(&saved()?).values() {
        let ident = &record["identity"];
        if exact_device(ident, &current).is_err() {
            continue;
        }
        for (key, value) in values(record, "values") {
            let Some(field) = field(&key) else {
                continue;
            };
            let Ok(device) = devices().and_then(|items| exact_device(ident, &items)) else {
                break;
            };
            let actual = current_value(&device, field);
            if !actual.is_null() && actual != value {
                let _ = apply_value(ident, field, &value);
            }
        }
    }
    Ok(())
}
fn watch() -> Result<()> {
    let mut stream = connect()?;
    send(&mut stream, 2, "[\"input\"]")?;
    let (_, accepted) = response(&mut stream)?;
    if accepted["success"] != true {
        return Err("Input event subscription failed".into());
    }
    restore_saved()?;
    stream.set_read_timeout(None).map_err(|e| e.to_string())?;
    loop {
        let (kind, event) = response(&mut stream)?;
        if kind == 0x80000015 && event["change"] == "added" {
            thread::sleep(Duration::from_millis(100));
            restore_saved()?;
        }
    }
}
fn main() {
    if env::args().nth(1).as_deref() == Some("watch") {
        if let Err(error) = watch() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let mut line = String::new();
    let result = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            serde_json::from_str::<Value>(line.lines().next().unwrap_or(""))
                .map_err(|e| e.to_string())
        })
        .and_then(|request| handle(&request));
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => println!("{}", json!({"available":false,"devices":[],"error":error})),
    }
}

#[cfg(test)]
mod tests {
    use super::device::safe_identifier;
    use super::*;
    #[test]
    fn validates_only_exact_device_controls() {
        assert!(safe_identifier("1:2:Mouse_1"));
        for bad in [
            "*",
            "type:pointer",
            "1:2:bad;exec",
            "1:2:bad\"",
            "1:2:bad\n",
        ] {
            assert!(!safe_identifier(bad));
        }
        assert!(valid(field("tap").unwrap(), &json!(true)));
        assert!(!valid(field("tap").unwrap(), &json!(1)));
        assert!(!valid(field("repeat_rate").unwrap(), &json!(1.2)));
        assert!(!valid(field("repeat_rate").unwrap(), &json!(true)));
    }
}
