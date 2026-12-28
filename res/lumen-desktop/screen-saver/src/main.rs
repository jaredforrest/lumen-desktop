//! Decorative screen saver preferences and a fail-closed compositor lock snapshot.
use serde_json::{Value, json};
use std::env;
use std::fs::OpenOptions;
use std::io::{BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;
const MAGIC: &[u8; 6] = b"i3-ipc";

fn settings(args: &[&str]) -> Result<Value> {
    let output = Command::new("lumen-nix-settings")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

mod lock;
use lock::lock_snapshot;
fn status() -> Result<Value> {
    let mut preferences = json!({"enabled":false,"idleSeconds":300,"motion":true});
    if let Some(saved) = settings(&["read"])?["screenSaver"].as_object() {
        for (key, value) in saved {
            preferences[key] = value.clone();
        }
    }
    Ok(json!({"preferences":preferences,"lock":lock_snapshot(),"error":""}))
}

fn runtime() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?,
    ))
}

fn set_preference(request: &Value) -> Result<Value> {
    let key = request["key"]
        .as_str()
        .ok_or("Unsupported screen saver preference or value.")?;
    let value = &request["value"];
    let valid = match key {
        "enabled" | "motion" => value.is_boolean(),
        "idleSeconds" => value
            .as_u64()
            .is_some_and(|number| (15..=7200).contains(&number)),
        _ => false,
    };
    if !valid {
        return Err("Unsupported screen saver preference or value.".into());
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(runtime()?.join("screen-saver.lock"))
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let mut current = json!({"enabled":false,"idleSeconds":300,"motion":true});
    if let Some(saved) = settings(&["read"])?["screenSaver"].as_object() {
        for (name, value) in saved {
            current[name] = value.clone();
        }
    }
    current[key] = value.clone();
    settings(&["set", "screenSaver", &current.to_string()])?;
    drop(file);
    status()
}
fn handle(request: &Value) -> Result<Value> {
    if !request.is_object() {
        return Err("A screen saver request object is required.".into());
    }
    match request["action"].as_str() {
        Some("set") => set_preference(request),
        Some("status") => status(),
        _ => Err("Unsupported screen saver action.".into()),
    }
}

fn main() {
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
        Err(error) => println!("{}", json!({"error":error})),
    }
}

#[cfg(test)]
mod tests;
