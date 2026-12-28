//! Desktop ZIP intent: open Files, then queue its window-independent operation.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
fn archive_path(value: &str) -> Result<PathBuf, String> {
    if let Some(uri) = value.strip_prefix("file:") {
        let path = if let Some(rest) = uri.strip_prefix("//localhost/") {
            format!("/{rest}")
        } else if let Some(rest) = uri.strip_prefix("///") {
            format!("/{rest}")
        } else if uri.starts_with('/') && !uri.starts_with("//") {
            uri.to_owned()
        } else {
            return Err("Only local ZIP files are supported".into());
        };
        if path.contains(['?', '#']) {
            return Err("File URLs must escape query and fragment characters".into());
        }
        let mut decoded = Vec::new();
        let bytes = path.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                if i + 2 >= bytes.len() {
                    return Err("Invalid file URL".into());
                }
                let hex =
                    std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|_| "Invalid file URL")?;
                decoded.push(u8::from_str_radix(hex, 16).map_err(|_| "Invalid file URL")?);
                i += 3;
            } else {
                decoded.push(bytes[i]);
                i += 1;
            }
        }
        let decoded = String::from_utf8(decoded).map_err(|_| "File names must use valid UTF-8")?;
        lumen_file_jobs::local_path(&decoded)
    } else {
        if value.contains("://") {
            return Err("Only local ZIP files are supported".into());
        }
        lumen_file_jobs::local_path(value)
    }
}
fn request(runtime: &Path, data: &Value) -> Result<Value, String> {
    let mut socket = UnixStream::connect(runtime.join("lumen-file-operations.sock"))
        .map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    writeln!(socket, "{data}").map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(socket)
        .take(4 * 1024 * 1024)
        .read_line(&mut reply)
        .map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
    if let Some(error) = reply["error"].as_str() {
        return Err(error.to_owned());
    }
    Ok(reply)
}
fn reveal(launcher: &str, path: &Path) -> Result<(), String> {
    if Command::new(launcher)
        .arg(path)
        .status()
        .map_err(|e| e.to_string())?
        .success()
    {
        Ok(())
    } else {
        Err("Files could not reveal the archive folder".into())
    }
}
fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--files-launcher") {
        return Err("Files launcher is required".into());
    }
    let launcher = args.next().ok_or("Files launcher is required")?;
    let paths = args
        .map(|p| archive_path(&p))
        .collect::<Result<Vec<_>, _>>()?;
    if paths.is_empty() {
        return Err("Select a ZIP archive".into());
    }
    for p in &paths {
        if !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("zip"))
            || !std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
        {
            return Err("Select regular ZIP archives".into());
        }
    }
    let parent = paths[0].parent().ok_or("ZIP has no parent folder")?;
    reveal(&launcher, parent)?;
    let runtime =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("Desktop session is unavailable")?);
    let reply = request(
        &runtime,
        &json!({"action":"job-start","operation":"extract","paths":paths,"destination":parent}),
    )?;
    let id = reply["job"]
        .as_str()
        .ok_or("Extraction worker did not return an operation ID")?;
    wait_for_extraction(&runtime, id, &launcher)
}
fn wait_for_extraction(runtime: &Path, id: &str, launcher: &str) -> Result<(), String> {
    loop {
        let status = request(runtime, &json!({"action":"job-status"}))?;
        let job = status["jobs"]
            .as_array()
            .and_then(|jobs| jobs.iter().find(|job| job["id"] == id))
            .ok_or("Extraction operation is no longer available")?;
        match job["state"].as_str().unwrap_or("") {
            "running" | "cancelling" => std::thread::sleep(Duration::from_millis(200)),
            "complete" => {
                return reveal(
                    launcher,
                    Path::new(
                        job["selected"]
                            .as_str()
                            .ok_or("Extracted folder is unavailable")?,
                    ),
                );
            }
            "cancelled" => return Ok(()),
            _ => {
                return Err(job["errors"]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| "Extraction was interrupted; the ZIP was kept".into()));
            }
        }
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Could not extract ZIP: {error}");
        let _ = Command::new("notify-send")
            .args([
                "--app-name=Files",
                "--icon=folder",
                "--",
                "Could not extract ZIP",
                &error,
            ])
            .status();
        std::process::exit(1);
    }
}
