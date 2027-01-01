//! Local PNG/JPEG references and exact-display background selection.
use image::{ImageFormat, ImageReader};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;
fn runtime() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?,
    ))
}
fn lock(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(file)
}
fn key_for(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn settings(args: &[&str]) -> Result<Value> {
    let output = Command::new("lumen-nix-settings")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(serde_json::from_slice::<Value>(&output.stdout)
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| String::from_utf8_lossy(&output.stderr).trim().to_owned()));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
fn saved() -> Result<Value> {
    Ok(settings(&["read"])?["wallpaper"].clone())
}
fn save(value: &Value) -> Result<()> {
    settings(&["set", "wallpaper", &value.to_string()]).map(|_| ())
}
fn sway(args: &[&str]) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("5s")
        .arg("swaymsg")
        .arg("-r")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("The compositor did not respond".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
fn outputs() -> Result<Vec<Value>> {
    Ok(sway(&["-t", "get_outputs"])?
        .as_array()
        .cloned()
        .ok_or("Invalid display inventory")?
        .into_iter()
        .filter(|item| item["active"] == true)
        .collect())
}
fn identity(output: &Value) -> String {
    let values: Vec<&str> = ["make", "model", "serial"]
        .iter()
        .map(|key| output[*key].as_str().unwrap_or(""))
        .collect();
    if values.iter().all(|value| !value.is_empty()) && !matches!(values[2], "Unknown" | "0") {
        format!("display:{}", json!(values))
    } else {
        format!("connector:{}", output["name"].as_str().unwrap_or(""))
    }
}

mod metadata;
mod render;
mod selection;
use metadata::image_info;
use render::{apply, watch};
use selection::{browse, fallback, object, status};
fn change(request: &Value) -> Result<Value> {
    let scope = request["scope"]
        .as_str()
        .ok_or("Choose all displays or one connected display.")?;
    if !matches!(scope, "default" | "display") {
        return Err("Choose all displays or one connected display.".into());
    }
    let image = &request["image"];
    if let Some(path) = image.as_str() {
        image_info(path)?;
    } else if !image.is_null() {
        return Err("Choose an absolute local PNG or JPEG file.".into());
    }
    let _lock = lock(&runtime()?.join("wallpaper.lock"))?;
    let current = saved()?;
    let mut value =
        json!({"defaultImage":current["defaultImage"],"displays":object(&current["displays"])});
    if scope == "default" {
        value["defaultImage"] = image.clone();
    } else {
        let target = request["identity"].as_str().unwrap_or("");
        let matching: Vec<Value> = status()?["outputs"]
            .as_array()
            .into_iter()
            .flat_map(|rows| rows.iter())
            .filter(|row| row["identity"] == target)
            .cloned()
            .collect();
        if matching.len() != 1 {
            return Err(
                "The selected display is disconnected or ambiguous. Refresh and choose again."
                    .into(),
            );
        }
        let key = key_for(target);
        let displays = value["displays"].as_object_mut().ok_or("Invalid wallpaper display settings")?;
        if image.is_null() {
            displays.remove(&key);
        } else {
            displays.insert(key, json!({"identity":target,"image":image}));
        }
    }
    save(&value)?;
    drop(_lock);
    apply()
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
        .and_then(|request| {
            if !request.is_object() {
                return Err("A wallpaper request object is required.".into());
            }
            match request["action"].as_str() {
                Some("browse") => browse(request["path"].as_str()),
                Some("status") => status(),
                Some("set") => change(&request),
                _ => Err("Unsupported wallpaper action.".into()),
            }
        });
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => println!("{}", json!({"available":false,"error":error})),
    }
}
