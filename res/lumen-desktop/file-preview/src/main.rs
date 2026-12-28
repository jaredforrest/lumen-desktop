//! Bounded local Finder and Spotlight previews.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, String>;
fn uri(path: &Path) -> String {
    let mut value = "file://".to_owned();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            value.push(*byte as char);
        } else {
            value.push_str(&format!("%{byte:02X}"));
        }
    }
    value
}
fn limited(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("timeout")
        .args([
            "--signal=KILL",
            "8s",
            "prlimit",
            "--as=805306368",
            "--cpu=6",
            "--fsize=16777216",
            "--",
        ])
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(if matches!(output.status.code(), Some(124 | 137)) {
            "Preview helper timed out"
        } else {
            "Preview helper failed"
        }
        .into());
    }
    Ok(output.stdout)
}
mod content;
mod formats;
mod pdf;
#[cfg(test)]
mod tests;
fn preview(value: &str, page: u32, resolution: u32) -> Result<Value> {
    let page = page.clamp(1, 100000);
    let resolution = resolution.clamp(600, 2400);
    let path = Path::new(value);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().map_err(|e| e.to_string())?.join(path)
    };
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .ok_or("Invalid preview path")?
        .to_string_lossy()
        .into_owned();
    let result = json!({"path":path,"name":name,"title":name,"size":metadata.len(),
        "mtime":metadata.mtime() as f64+metadata.mtime_nsec() as f64/1e9,
        "type":"generic","text":"This format has no supported preview","reason":"unsupported"});
    if metadata.is_dir() {
        return folder(&path, result);
    }
    if !metadata.is_file() {
        return Ok(result);
    }
    formats::regular(&path, &metadata, page, resolution, result)
}
fn folder(path: &Path, mut result: Value) -> Result<Value> {
    let mut children = Vec::new();
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let filename = entry.file_name().to_string_lossy().into_owned();
        if !filename.starts_with('.') {
            children.push(format!(
                "{}{}",
                filename,
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    "/"
                } else {
                    ""
                }
            ));
        }
        if children.len() >= 21 {
            break;
        }
    }
    let truncated = children.len() > 20;
    children.truncate(20);
    children.sort_by_key(|name| name.to_lowercase());
    result["type"] = json!("folder");
    result["reason"] = Value::Null;
    result["text"] = json!(if children.is_empty() {
        "Empty folder".into()
    } else {
        children.join("\n")
    });
    result["truncated"] = json!(truncated);
    return Ok(result);
}
fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let result = args
        .first()
        .ok_or_else(|| "Missing preview path".to_owned())
        .and_then(|path| {
            let page = args
                .get(1)
                .map(|value| value.parse::<u32>().map_err(|e| e.to_string()))
                .transpose()?
                .unwrap_or(1);
            let resolution = args
                .get(2)
                .map(|value| value.parse::<u32>().map_err(|e| e.to_string()))
                .transpose()?
                .unwrap_or(1400);
            preview(path, page, resolution)
        });
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => println!("{}", json!({"error":error})),
    }
}
