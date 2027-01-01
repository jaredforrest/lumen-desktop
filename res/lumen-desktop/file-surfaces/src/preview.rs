//! Owned preview session shared by Files, Search, and Quick Look.
use crate::captured::{Captured, Facts, Unavailable};
use crate::line_service::LineService;
use crate::markup;
use crate::requests::PreviewRequests;
use crate::snapshots::Snapshots;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, Metadata};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub type Identity = Box<dyn Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync>;
pub type Validate = Box<dyn Fn(&Path, &str) -> Result<(), String> + Send + Sync>;
pub type Resources = Snapshots<Identity, Validate>;

fn unavailable(reason: &'static str, message: &'static str) -> Unavailable {
    Unavailable { reason, message }
}

pub fn token(generation: &str, path: &Path, info: &Metadata) -> Result<String, String> {
    let path = serde_json::to_string(&path.to_string_lossy().as_ref())
        .map_err(|error| error.to_string())?;
    let facts = format!(
        "[{path}, {}, {}, {}, {}, {}]",
        info.dev(),
        info.ino(),
        info.ctime() * 1_000_000_000 + info.ctime_nsec(),
        info.mtime() * 1_000_000_000 + info.mtime_nsec(),
        info.len()
    );
    Ok(format!(
        "{generation}:{}",
        hex::encode(Sha256::digest(facts.as_bytes()))
    ))
}

pub fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(*byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

pub fn local_uri(value: &str) -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStringExt;
    let encoded = value
        .strip_prefix("file:///")
        .ok_or("Unsupported preview resource")?;
    let encoded = format!("/{encoded}");
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut input = encoded.as_bytes().iter().copied();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input.next().and_then(|part| (part as char).to_digit(16));
            let low = input.next().and_then(|part| (part as char).to_digit(16));
            let (Some(high), Some(low)) = (high, low) else {
                return Err("Unsupported preview resource".into());
            };
            bytes.push(((high << 4) | low) as u8);
        } else {
            bytes.push(byte);
        }
    }
    if bytes.contains(&0) {
        return Err("Unsupported preview resource".into());
    }
    Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

pub struct PreviewSession {
    pub generation: String,
    pub actions: Captured,
    pub resources: Arc<Resources>,
    pub requests: PreviewRequests<Identity, Validate>,
    tags: Mutex<LineService>,
}

impl PreviewSession {
    pub fn new() -> Result<Self, Unavailable> {
        let mut random = [0_u8; 16];
        getrandom::fill(&mut random).map_err(|_| {
            unavailable(
                "provider_failure",
                "Preview provider identity is unavailable",
            )
        })?;
        let generation = hex::encode(random);
        let source = generation.clone();
        let identity: Identity = Box::new(move |path, info| token(&source, path, info));
        let source = generation.clone();
        let validate: Validate = Box::new(move |path, expected| {
            if !path.is_absolute()
                || fs::symlink_metadata(path)
                    .map_err(|error| error.to_string())?
                    .file_type()
                    .is_symlink()
            {
                return Err("The selected preview changed".into());
            }
            let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
            if token(&source, path, &info)? != expected {
                return Err("The selected preview changed".into());
            }
            Ok(())
        });
        let resources = Arc::new(Snapshots::new(identity, validate)?);
        let requests = PreviewRequests::new(resources.clone())?;
        Ok(Self {
            generation,
            actions: Captured::new()?,
            resources,
            requests,
            tags: Mutex::new(LineService::new(
                std::env::var("LUMEN_FILE_TAGS_BIN").unwrap_or_else(|_| "lumen-file-tags".into()),
            )),
        })
    }

    pub fn identity(&self, path: &Path, info: &Metadata) -> Result<String, Unavailable> {
        token(&self.generation, path, info)
            .map_err(|_| unavailable("provider_failure", "Preview identity is unavailable"))
    }

    fn tag_identity(&self, info: &Metadata, expected: &Value) -> Result<Value, Unavailable> {
        let response = self
            .tags
            .lock()
            .map_err(|_| unavailable("provider_failure", "File tags are unavailable"))?
            .tag(&json!({
                "action":"identity","device":info.dev(),"inode":info.ino(),"expected":expected,
            }))
            .map_err(|_| unavailable("source_changed", "The selected preview changed"))?;
        if response["matches"] != true {
            return Err(unavailable(
                "source_changed",
                "The selected preview changed",
            ));
        }
        Ok(response["wire"].clone())
    }

    fn shared_preview(&self, path: &Path, page: u64) -> Result<Value, Unavailable> {
        let helper =
            std::env::var("LUMEN_FILE_PREVIEW_BIN").unwrap_or_else(|_| "lumen-file-preview".into());
        let output = Command::new("timeout")
            .arg("12s")
            .arg(helper)
            .arg(path)
            .arg(page.to_string())
            .output()
            .map_err(|_| unavailable("provider_failure", "The preview provider is unavailable"))?;
        if !output.status.success() || output.stdout.len() > 8 * 1024 * 1024 {
            return Err(unavailable(
                "provider_failure",
                "The preview provider failed",
            ));
        }
        let result: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
            unavailable(
                "provider_failure",
                "The preview provider returned invalid data",
            )
        })?;
        if result.get("error").is_some() {
            return Err(unavailable(
                "provider_failure",
                "The preview provider failed",
            ));
        }
        Ok(result)
    }
}
mod action;
mod content;
mod render;
#[cfg(test)]
mod tests;
