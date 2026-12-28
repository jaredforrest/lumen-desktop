//! Private, generation-scoped Google calendar cache for the native EDS adapter.
use chrono::{Datelike, NaiveDate, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::eds::{self, FetchError};
use std::time::{Duration, Instant};

const MAX_RESPONSE: u64 = 8 * 1024 * 1024;

fn read_json(path: &Path, default: Value) -> Value {
    let Ok(file) = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
    else {
        return default;
    };
    if !file
        .metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_RESPONSE)
    {
        return default;
    }
    let mut bytes = Vec::new();
    if file.take(MAX_RESPONSE + 1).read_to_end(&mut bytes).is_err()
        || bytes.len() as u64 > MAX_RESPONSE
    {
        return default;
    }
    serde_json::from_slice(&bytes).unwrap_or(default)
}

fn private_write(path: &Path, value: &Value) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid calendar cache path")?;
    fs::create_dir_all(parent).map_err(|_| "The calendar cache could not be written")?;
    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
        .map_err(|_| "The calendar cache could not be written")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|_| "The calendar cache could not be written")?;
    serde_json::to_writer(&mut temporary, value)
        .map_err(|_| "The calendar cache could not be written")?;
    temporary
        .flush()
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|_| "The calendar cache could not be written")?;
    temporary
        .persist(path)
        .map_err(|_| "The calendar cache could not be written")?;
    Ok(())
}

fn source_file(settings: &Path) -> PathBuf {
    settings.join("sources.json")
}
fn sources(settings: &Path) -> Value {
    read_json(
        &source_file(settings),
        json!({"accounts":[],"calendars":[]}),
    )
}

/// Match Python's JSON spelling for the sorted account/source fingerprint.
pub fn generation(source_manifest: &Value) -> String {
    if !source_manifest["accounts"]
        .as_array()
        .is_some_and(|items| !items.is_empty())
    {
        return String::new();
    }
    let mut pairs: Vec<(&str, &str)> = source_manifest["calendars"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| Some((item["accountId"].as_str()?, item["id"].as_str()?)))
        .collect();
    pairs.sort_unstable();
    let parts: Vec<String> = pairs
        .iter()
        .map(|(account, id)| {
            format!(
                "[{}, {}]",
                serde_json::to_string(account).unwrap(),
                serde_json::to_string(id).unwrap()
            )
        })
        .collect();
    let encoded = format!("[{}]", parts.join(", "));
    hex::encode(Sha256::digest(encoded.as_bytes()))
}

pub fn metadata_dir(settings: &Path) -> PathBuf {
    settings.join("eds").join({
        let fingerprint = generation(&sources(settings));
        if fingerprint.is_empty() {
            "unconfigured".into()
        } else {
            fingerprint
        }
    })
}

pub fn month_file(root: &Path, month: NaiveDate) -> PathBuf {
    metadata_dir(&root.join("google-settings"))
        .join("months")
        .join(format!("{:04}-{:02}.json", month.year(), month.month()))
}

pub fn read_month(root: &Path, month: NaiveDate) -> Value {
    read_json(&month_file(root, month), json!({"calendars":{}}))
}

pub fn cached_status(settings: &Path) -> Value {
    status_with(settings, false, || unreachable!())
}

// Cache files are untrusted. Only fixed labels may reach the parent journal.
fn categories(saved: &Value) -> Vec<&'static str> {
    ["temporary", "authentication", "offline", "unknown"]
        .into_iter()
        .filter(|name| {
            saved["categories"]
                .as_array()
                .is_some_and(|values| values.iter().any(|item| item.as_str() == Some(*name)))
        })
        .collect()
}

fn status_with<D>(settings: &Path, refresh: bool, discover: D) -> Value
where
    D: FnOnce() -> Result<Value, String>,
{
    let mut native_error = false;
    let manifest = if refresh {
        match discover().and_then(|value| refresh_manifest(settings, value)) {
            Ok(value) => value,
            Err(_) => {
                native_error = true;
                sources(settings)
            }
        }
    } else {
        sources(settings)
    };
    let saved = read_json(&metadata_dir(settings).join("status.json"), json!({}));
    let accounts = manifest["accounts"].as_array();
    let calendars = manifest["calendars"].as_array();
    let mut error = if native_error {
        "Online Accounts could not be checked. Previously downloaded events remain available."
            .to_owned()
    } else {
        saved["error"].as_str().unwrap_or("").to_owned()
    };
    if accounts.is_some_and(|items| !items.is_empty()) && calendars.is_some_and(Vec::is_empty) {
        error = if manifest["pendingDiscovery"] != false {
            "Google is connected. Waiting for calendar discovery; try Sync Now shortly."
        } else {
            "Google is connected, but no calendars are enabled in the calendar service."
        }
        .into();
    }
    if accounts
        .into_iter()
        .flatten()
        .any(|item| item["attentionNeeded"] == true)
    {
        error = "Google needs you to sign in again. Open Google Setup.".into();
    }
    json!({
        "configured":manifest["accounts"].as_array().is_some_and(|items|!items.is_empty()),
        "calendars":manifest["calendars"],"generation":generation(&manifest),
        "lastSuccess":saved["lastSuccess"].as_str().unwrap_or(""),
        "error":error,"mode":"eds","categories":categories(&saved)
    })
}

pub fn status(settings: &Path, refresh: bool) -> Value {
    status_with(settings, refresh, eds::discover)
}

pub(crate) fn refresh_manifest(settings: &Path, mut discovered: Value) -> Result<Value, String> {
    let previous = sources(settings);
    eds::preserve_access_roles(&previous, &mut discovered);
    if previous != discovered {
        private_write(&source_file(settings), &discovered)?;
    }
    Ok(discovered)
}

mod sync;
pub use sync::sync_month;
#[cfg(test)]
mod tests;
