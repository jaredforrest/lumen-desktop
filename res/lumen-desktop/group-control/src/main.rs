use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{BufRead, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;
const MAX: usize = 1024 * 1024;

fn id(value: &Value, zero: bool) -> Result<u64> {
    value
        .as_u64()
        .filter(|number| (zero || *number > 0) && *number <= i64::MAX as u64)
        .ok_or("Invalid native group identity".into())
}
fn flag(value: &Value) -> bool {
    value.as_bool() == Some(true)
}
fn window_mode(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|mode| matches!(*mode, "all_together" | "one_at_a_time"))
        .ok_or("Invalid group window presentation mode".into())
}
fn object(value: &Value) -> Result<&serde_json::Map<String, Value>> {
    value.as_object().ok_or("Invalid native group facts".into())
}
fn rows(value: &Value, max: usize) -> Result<&Vec<Value>> {
    value
        .as_array()
        .filter(|rows| rows.len() <= max)
        .ok_or("Invalid native group list".into())
}

mod commands;
mod facts;
mod watch;
use commands::{activate, apply_mode};
use facts::{group_facts, project};
use watch::{watch_drag, watch_groups};
fn epoch(path: &Path) -> Result<String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    // SAFETY: getuid returns the caller UID by value without accessing any input pointers.
    if !metadata.file_type().is_socket() || metadata.uid() != unsafe { libc::getuid() } {
        return Err("Compositor endpoint is not an owned socket".into());
    }
    let raw = format!(
        "{}:{}:{}",
        metadata.dev(),
        metadata.ino(),
        metadata.ctime() as i128 * 1_000_000_000 + metadata.ctime_nsec() as i128
    );
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes()))[..24].to_owned())
}
fn socket(path: &Path, timeout: Duration) -> Result<UnixStream> {
    let stream = UnixStream::connect(path).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|error| error.to_string())?;
    Ok(stream)
}
fn send(stream: &mut UnixStream, kind: u32, value: &str) -> Result<()> {
    if value.len() > MAX {
        return Err("Oversized compositor request".into());
    }
    let mut packet = Vec::with_capacity(14 + value.len());
    packet.extend_from_slice(b"i3-ipc");
    packet.extend_from_slice(&(value.len() as u32).to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(value.as_bytes());
    stream.write_all(&packet).map_err(|error| error.to_string())
}
fn receive(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0_u8; 14];
    stream
        .read_exact(&mut header)
        .map_err(|error| error.to_string())?;
    if &header[..6] != b"i3-ipc" {
        return Err("Invalid IPC header".into());
    }
    let size =
        u32::from_le_bytes(header[6..10].try_into().map_err(|_| "Invalid IPC header")?) as usize;
    let kind = u32::from_le_bytes(
        header[10..14]
            .try_into()
            .map_err(|_| "Invalid IPC header")?,
    );
    if size > MAX {
        return Err("Oversized IPC response".into());
    }
    let mut body = vec![0_u8; size];
    stream
        .read_exact(&mut body)
        .map_err(|error| error.to_string())?;
    Ok((
        kind,
        serde_json::from_slice(&body).map_err(|_| "Invalid IPC JSON")?,
    ))
}
struct Native {
    path: PathBuf,
    epoch: String,
    stream: UnixStream,
}
impl Native {
    fn open() -> Result<Self> {
        let path =
            PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No compatible compositor endpoint")?);
        let identity = epoch(&path)?;
        Ok(Self {
            stream: socket(&path, Duration::from_secs(2))?,
            path,
            epoch: identity,
        })
    }
    fn query(&mut self, kind: u32, value: &str) -> Result<Value> {
        send(&mut self.stream, kind, value)?;
        let (reply, data) = receive(&mut self.stream)?;
        if reply != kind {
            return Err("Unexpected compositor reply".into());
        }
        Ok(data)
    }
    fn verify(&self) -> Result<()> {
        if epoch(&self.path)? == self.epoch {
            Ok(())
        } else {
            Err("The compositor session changed".into())
        }
    }
    fn group_snapshot(&mut self) -> Result<Value> {
        let tree = self.query(4, "")?;
        let outputs = self.query(3, "")?;
        let workspaces = self.query(1, "")?;
        let version = self.query(7, "")?;
        let result = project(&tree, &outputs, &workspaces, &version, &self.epoch)?;
        self.verify()?;
        Ok(result)
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [mode] if mode == "watch" => watch_groups(),
        [mode] if mode == "drag" => watch_drag(),
        [mode] if mode == "select" || mode == "membership" || mode == "mode" => {
            let mut bytes = Vec::new();
            let result = std::io::stdin()
                .lock()
                .take((MAX + 1) as u64)
                .read_until(b'\n', &mut bytes)
                .map_err(|error| error.to_string())
                .and_then(|_| {
                    if bytes.len() > MAX {
                        return Err("Group request exceeds its declared limit".into());
                    }
                    let data: Value =
                        serde_json::from_slice(&bytes).map_err(|_| "Invalid group request")?;
                    let response = if mode == "mode" {
                        apply_mode(&data)?
                    } else {
                        activate(mode == "membership", &data)?
                    };
                    println!("{response}");
                    Ok(())
                });
            result
        }
        _ => Err("Group command required".into()),
    };
    if let Err(error) = result {
        if !matches!(args.as_slice(), [mode] if mode == "watch" || mode == "drag") {
            println!("{}", json!({"error":error}));
        }
    }
}

#[cfg(test)]
mod tests;
