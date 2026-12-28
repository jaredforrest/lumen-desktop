//! A scoped, persistent local filename index.
use crate::line_service::LineService;
use crate::preview::{PreviewSession, token as preview_token};
use chrono::{Local, NaiveDate, TimeZone};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use rusqlite::{Connection, params, params_from_iter, types::Value as SqlValue};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use unicode_casefold::UnicodeCaseFold;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub type Result<T> = std::result::Result<T, String>;
const LIMIT: usize = 150000;
const SKIP: &[&str] = &[
    "node_modules",
    "vendor",
    "target",
    "build",
    "dist",
    "__pycache__",
    "venv",
    "Cache",
    "Code Cache",
    "GPUCache",
    "component_crx_cache",
    "blob_storage",
];
fn skipped(name: &str) -> bool {
    name.starts_with('.') || SKIP.contains(&name)
}
pub fn normalize(value: &str) -> String {
    value
        .nfkd()
        .case_fold()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}
fn now_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .min(i64::MAX as u128) as i64
}
fn uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut result = "file://".to_owned();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            result.push(*byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().unwrap_or_default().join(path)
    }
}
pub fn configured_roots() -> Result<Vec<PathBuf>> {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let names = if let Ok(override_roots) = env::var("LUMEN_SEARCH_ROOTS") {
        serde_json::from_str::<Vec<String>>(&override_roots).map_err(|e| e.to_string())?
    } else {
        [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Music",
            "Videos",
            "data",
        ]
        .iter()
        .map(|name| home.join(name).to_string_lossy().into_owned())
        .collect()
    };
    let mut roots = Vec::new();
    for name in names {
        let path = if name == "~" {
            home.clone()
        } else if let Some(rest) = name.strip_prefix("~/") {
            home.join(rest)
        } else {
            PathBuf::from(name)
        };
        let path = absolute(&path);
        let path = path.canonicalize().unwrap_or(path);
        if roots.iter().any(|root: &PathBuf| path.starts_with(root)) {
            continue;
        }
        roots.retain(|root| !root.starts_with(&path));
        roots.push(path);
    }
    Ok(roots)
}
#[derive(Default)]
struct Status {
    count: usize,
    limited: bool,
    unreadable: usize,
    last_scan: Option<Instant>,
}
pub struct Index {
    roots: Vec<PathBuf>,
    database: PathBuf,
    status: Mutex<Status>,
    scanning: AtomicBool,
    closed: AtomicBool,
    watched: Mutex<HashSet<PathBuf>>,
    watcher: Mutex<RecommendedWatcher>,
    changes: Sender<PathBuf>,
    emit: Arc<dyn Fn(Value) + Send + Sync>,
    tags: Mutex<LineService>,
    source_generation: String,
}
mod monitor;
mod query;
mod refresh;
mod scan;
mod selection;
mod storage;
#[cfg(test)]
mod tests;
struct Entry {
    name: String,
    kind: fs::FileType,
    metadata: fs::Metadata,
    path: PathBuf,
}
impl Entry {
    fn read(entry: std::io::Result<fs::DirEntry>) -> std::io::Result<Option<Self>> {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            return Ok(None);
        }
        let kind = entry.file_type()?;
        if kind.is_symlink()
            || (kind.is_dir() && SKIP.contains(&name.as_str()))
            || (!kind.is_dir() && !kind.is_file())
        {
            return Ok(None);
        }
        let metadata = entry.metadata()?;
        let path = absolute(&entry.path());
        Ok(Some(Self {
            name,
            kind,
            metadata,
            path,
        }))
    }
}
mod filters;
type IndexRow = (String, String, String, String, i64, i64, f64, i64, String);
