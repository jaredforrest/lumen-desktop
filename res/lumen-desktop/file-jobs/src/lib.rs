//! Window-independent file operations with no overwrite and private recovery history.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

pub type JobResult<T> = Result<T, String>;
pub mod archive;
mod copy_undo;
pub mod trash;

mod batch;
mod copy;
mod journal;
mod metadata;
mod operations;
mod request;
mod transfer;
mod trash_items;
use metadata::{
    copy_tag_metadata, make_writable, metadata_signature, move_exact, preserve_times, signature,
    snapshot, snapshot_metadata, sync_directory, sync_tree,
};
fn python_json(value: &Value) -> String {
    match value {
        Value::String(value) => serde_json::to_string(value)
            .unwrap()
            .chars()
            .map(|ch| {
                if ch.is_ascii() {
                    ch.to_string()
                } else {
                    ch.encode_utf16(&mut [0; 2])
                        .iter()
                        .map(|code| format!("\\u{code:04x}"))
                        .collect::<String>()
                }
            })
            .collect(),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(python_json)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Object(values) => format!(
            "{{{}}}",
            values
                .iter()
                .map(|(key, value)| format!("{}: {}", python_json(&json!(key)), python_json(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => value.to_string(),
    }
}

fn request_fingerprint(
    operation: &str,
    paths: &[String],
    destination: Value,
    conflict: &str,
) -> String {
    let payload =
        json!({"operation":operation,"paths":paths,"destination":destination,"conflict":conflict});
    format!("{:x}", Sha256::digest(python_json(&payload).as_bytes()))
}

pub fn local_path(value: &str) -> JobResult<PathBuf> {
    if value.is_empty() || value.contains('\0') {
        return Err("A local path is required".into());
    }
    let path = if let Some(rest) = value.strip_prefix("~/") {
        PathBuf::from(env::var_os("HOME").ok_or("HOME is missing")?).join(rest)
    } else if value == "~" {
        PathBuf::from(env::var_os("HOME").ok_or("HOME is missing")?)
    } else {
        PathBuf::from(value)
    };
    let path = if path.is_absolute() {
        path
    } else {
        env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path)
    };
    let mut normal = PathBuf::from("/");
    for part in path.components() {
        match part {
            std::path::Component::Normal(name) => normal.push(name),
            std::path::Component::ParentDir => {
                normal.pop();
            }
            _ => (),
        }
    }
    Ok(normal)
}

pub use trash_items::trash_items;
use trash_items::{quote_path, restore_info, trash_root, unix_date, unquote_path};

fn now() -> JobResult<f64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs_f64())
}

fn uuid() -> JobResult<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|error| error.to_string())?
        .trim()
        .replace('-', ""))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Signature {
    dev: u64,
    ino: u64,
    mode: u32,
    size: u64,
    mtime_sec: i64,
    mtime_ns: i64,
}

#[derive(Clone)]
struct UndoRecord {
    source: PathBuf,
    destination: PathBuf,
    expected: BTreeMap<PathBuf, Signature>,
}

#[derive(Clone)]
enum UndoEntry {
    Move(UndoRecord),
    Copy(copy_undo::Record),
}
impl UndoEntry {
    fn kind(&self) -> &str {
        match self {
            Self::Move(_) => "move",
            Self::Copy(_) => "copy",
        }
    }
    fn label(&self) -> String {
        match self {
            Self::Move(_) => "Undo Last Move".into(),
            Self::Copy(record) => record.label(),
        }
    }
}
struct Transfer {
    destination: PathBuf,
    undo: Option<copy_undo::Record>,
    warning: Option<String>,
}
struct Inner {
    jobs: Vec<Value>,
    tokens: HashMap<String, Arc<AtomicBool>>,
    undo: Vec<UndoEntry>,
    warning: String,
}

pub struct Jobs {
    inner: Mutex<Inner>,
    journal: Option<PathBuf>,
}

pub fn default_journal() -> JobResult<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    Ok(base.join("lumen-desktop/operations/file-jobs.json"))
}

#[cfg(test)]
mod tests;
