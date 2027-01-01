//! Files listing and preference requests shared by the live QML surfaces.
use crate::captured::Facts;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use unicode_casefold::UnicodeCaseFold;

const LIMIT: usize = 5_000;
const TAG_IDS: &[&str] = &["red", "orange", "yellow", "green", "blue", "purple", "grey"];

fn fold(value: &str) -> String {
    value.case_fold().collect()
}

pub fn uri(path: &Path) -> String {
    let mut result = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            result.push(*byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is missing".into())
}

pub fn local_path(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.contains('\0') {
        return Err("A local path is required".into());
    }
    let expanded = if value == "~" {
        home()?
    } else if let Some(suffix) = value.strip_prefix("~/") {
        home()?.join(suffix)
    } else {
        PathBuf::from(value)
    };
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir()
            .map_err(|error| error.to_string())?
            .join(expanded)
    };
    let mut result = PathBuf::from("/");
    for part in absolute.components() {
        match part {
            Component::Normal(piece) => result.push(piece),
            Component::ParentDir => {
                result.pop();
            }
            Component::RootDir => result = PathBuf::from("/"),
            Component::CurDir | Component::Prefix(_) => (),
        }
    }
    Ok(result)
}

pub fn local_name(value: &str) -> Result<&str, String> {
    if value.is_empty() || value == "." || value == ".." || value.contains(['/', '\0']) {
        Err("Enter a name without a slash".into())
    } else {
        Ok(value)
    }
}

fn writable(path: &Path) -> bool {
    use std::ffi::CString;
    CString::new(path.as_os_str().as_bytes())
        // SAFETY: The CString remains terminated through the W_OK check.
        .is_ok_and(|value| unsafe { libc::access(value.as_ptr(), libc::W_OK) } == 0)
}

fn kind(name: &str, directory: bool) -> String {
    if directory {
        "Folder".into()
    } else {
        mime_guess::from_path(name)
            .first_raw()
            .unwrap_or("Document")
            .into()
    }
}

fn breadcrumbs(folder: &Path) -> Vec<Value> {
    folder.ancestors().collect::<Vec<_>>().into_iter().rev().map(|path| {
        json!({"name":path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or("/".into()),
                "path":path})
    }).collect()
}

/// Lists a local folder with the same bounds and metadata fields as the QML protocol.
/// `inspect` is the typed Rust colour-tag service, injected for process fixtures.
mod listing;
mod order;
mod rows;
mod settings;
pub use listing::listing;
pub use settings::preferences;
#[cfg(test)]
mod tests;
