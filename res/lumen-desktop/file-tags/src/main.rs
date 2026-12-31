//! Versioned colour tags bound to opened inodes and transported over JSON lines.
use serde_json::{Value, json};
use std::ffi::CString;
use std::fs::File;
use std::io::{BufRead, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const ATTRIBUTE: &std::ffi::CStr = c"user.lumen.tags.v1";
const MAX_RAW: usize = 4096;
const IDS: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "grey"];
const TAGS: [(&str, &str, &str); 7] = [
    ("red", "Red", "#e54b4b"),
    ("orange", "Orange", "#e79735"),
    ("yellow", "Yellow", "#d6b82f"),
    ("green", "Green", "#50a86b"),
    ("blue", "Blue", "#438ed6"),
    ("purple", "Purple", "#9b6ac6"),
    ("grey", "Grey", "#929298"),
];
type Result<T> = std::result::Result<T, String>;

fn cpath(value: &Path) -> Result<CString> {
    CString::new(value.as_os_str().as_bytes()).map_err(|_| "Invalid file path".into())
}
fn path<'a>(request: &'a Value, key: &str) -> Result<&'a Path> {
    request[key]
        .as_str()
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .map(Path::new)
        .ok_or_else(|| format!("Invalid {key} path"))
}
mod changes;
mod inspection;
mod metadata;
use changes::{copy_tags, write_tags};
use inspection::{describe_link, identity_details, inspect};
use metadata::{missing, projection, read_raw_fd, read_raw_path, unsupported, validate};
fn component(value: &Value) -> Result<u64> {
    if let Some(text) = value.as_str() {
        if text.is_empty()
            || text.len() > 20
            || (text.len() > 1 && text.starts_with('0'))
            || !text.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("Invalid or imprecise file identity".into());
        }
        return text
            .parse()
            .map_err(|_| "Invalid or imprecise file identity".into());
    }
    value
        .as_u64()
        .filter(|number| *number <= 9_007_199_254_740_991)
        .ok_or_else(|| "Invalid or imprecise file identity".into())
}

fn expected_identity(value: &Value) -> Result<Option<(u64, u64)>> {
    if value.is_null() {
        return Ok(None);
    }
    let object = value
        .as_object()
        .filter(|fields| {
            fields.len() == 2 && fields.contains_key("device") && fields.contains_key("inode")
        })
        .ok_or("Invalid file identity")?;
    Ok(Some((
        component(&object["device"])?,
        component(&object["inode"])?,
    )))
}

fn dispatch(request: &Value) -> Result<Value> {
    match request["action"].as_str() {
        Some("read") => Ok(projection(read_raw_path(path(request, "path")?))),
        Some("write") => write_tags(request),
        Some("copy") => copy_tags(request),
        Some("index") => {
            let result = projection(read_raw_path(path(request, "path")?));
            Ok(
                json!({"text":result["tags"].as_array().unwrap().iter().map(|tag|
                format!("|{}|",tag["id"].as_str().unwrap())).collect::<String>()}),
            )
        }
        Some("describe-link") => describe_link(request),
        Some("identity") => identity_details(request),
        Some("inspect") => inspect(request),
        _ => Err("Unknown colour tag action".into()),
    }
}

fn main() {
    let stdin = std::io::stdin();
    let mut stdin = stdin.lock();
    let mut stdout = std::io::stdout().lock();
    loop {
        let mut line = Vec::new();
        let mut oversized = false;
        let mut saw_input = false;
        loop {
            let chunk = match stdin.fill_buf() {
                Ok(chunk) => chunk,
                Err(_) => return,
            };
            if chunk.is_empty() {
                if !saw_input {
                    return;
                } else {
                    break;
                }
            }
            saw_input = true;
            let length = chunk
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(chunk.len(), |index| index + 1);
            let ended = chunk[length - 1] == b'\n';
            if line.len() + length > 1024 * 1024 {
                oversized = true;
            }
            if !oversized {
                line.extend_from_slice(&chunk[..length]);
            }
            stdin.consume(length);
            if ended {
                break;
            }
        }
        let result = if oversized {
            Err("Colour tag request is too large".into())
        } else {
            serde_json::from_slice::<Value>(&line)
                .map_err(|error| error.to_string())
                .and_then(|request| dispatch(&request))
        };
        let reply = result.unwrap_or_else(|error| json!({"error":error}));
        if writeln!(stdout, "{reply}")
            .and_then(|_| stdout.flush())
            .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
