//! Explicit local text and image actions. Never monitor typing or open detected links.
use chrono::NaiveDate;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

type ToolResult<T> = Result<T, String>;

fn xdg(name: &str, fallback: &str) -> ToolResult<PathBuf> {
    if let Some(value) = env::var_os(name) {
        return Ok(PathBuf::from(value));
    }
    Ok(PathBuf::from(env::var_os("HOME").ok_or("HOME is missing")?).join(fallback))
}

mod detection;
mod export;
mod ocr;
mod spelling;
mod subjects;
#[cfg(test)]
mod tests;
use detection::{detectors, quoted};
use export::{save_subject, subject_bytes};
use ocr::ocr;
use spelling::{check_spelling, learn, request_language};
use subjects::{cutout, subject_source};
fn command(
    program: &str,
    args: &[&str],
    input: Option<&[u8]>,
    seconds: u64,
) -> ToolResult<Vec<u8>> {
    let mut child = Command::new("timeout")
        .arg(format!("{seconds}s"))
        .arg(program)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(bytes) = input {
        child
            .stdin
            .take()
            .ok_or("No command input")?
            .write_all(bytes)
            .map_err(|error| error.to_string())?;
    }
    let result = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !result.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(result.stdout)
}

fn absolute(value: &str) -> ToolResult<PathBuf> {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path))
    }
}

fn temporary(prefix: &str) -> ToolResult<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let path = env::temp_dir().join(format!("{prefix}-{}-{stamp}", std::process::id()));
    fs::create_dir(&path).map_err(|error| error.to_string())?;
    Ok(path)
}

fn handle(data: &Value) -> ToolResult<Value> {
    let action = data["action"].as_str().unwrap_or("");
    match action {
        "cutout" => cutout(data["path"].as_str().ok_or("Missing path")?),
        "save-subject" => save_subject(
            &subjects::subjects()?,
            data["source"].as_str().ok_or("Missing source")?,
            data["destination"].as_str().ok_or("Missing destination")?,
            data["overwrite"] == true,
            &data["sourceFacts"],
        ),
        "copy-subject" => {
            let bytes = subject_bytes(
                &subjects::subjects()?,
                data["source"].as_str().ok_or("Missing source")?,
                &data["sourceFacts"],
            )?;
            command("wl-copy", &["--type", "image/png"], Some(&bytes), 5)?;
            Ok(json!({"message":"Transparent image copied"}))
        }
        "ocr" => ocr(
            data["path"].as_str().ok_or("Missing path")?,
            data["page"].as_i64().unwrap_or(1),
            data["seconds"].as_f64(),
        ),
        _ => text_action(action, data),
    }
}
fn text_action(action: &str, data: &Value) -> ToolResult<Value> {
    let text = data["text"].as_str().unwrap_or("");
    if text.is_empty() || text.chars().count() > 32768 {
        return Err("Enter between 1 and 32,768 characters".into());
    }
    match action {
        "spelling" => check_spelling(text, request_language(&data["language"])?),
        "learn" => learn(text, request_language(&data["language"])?),
        "detect" => detectors(text),
        "copy" => {
            command(
                "wl-copy",
                &["--type", "text/plain;charset=utf-8"],
                Some(text.as_bytes()),
                5,
            )?;
            Ok(json!({"message":"Copied"}))
        }
        _ => Err("Unknown contextual action".into()),
    }
}
fn main() {
    // SAFETY: umask takes a scalar mask before any private files are created.
    unsafe {
        libc::umask(0o077);
    }
    let mut line = String::new();
    let result = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|error| error.to_string())
        .and_then(|_| serde_json::from_str::<Value>(&line).map_err(|error| error.to_string()))
        .and_then(|request| handle(&request));
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => println!("{}", json!({"error":error})),
    }
}
