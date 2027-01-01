//! Declarative owned shortcut edits; dispatch remains compositor-owned.
mod candidate;
use lumen_shortcut_settings::{process, runtime};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{BufRead, Read, Write},
    os::{
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
fn read(path: &PathBuf) -> Result<(Vec<u8>, Value)> {
    // Declarative configuration may legitimately be a symlink into the store.
    // Validate the opened target before reading; never wait for a FIFO writer.
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Shortcut declarations must be regular files".into());
    }
    let mut bytes = Vec::new();
    file.take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 512 * 1024 {
        return Err("Shortcut declarations exceed their size limit".into());
    }
    let value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok((bytes, value))
}
fn directory() -> Result<PathBuf> {
    let base =
        PathBuf::from(env::var("XDG_RUNTIME_DIR").map_err(|_| "Session runtime is unavailable")?)
            .join("lumen-shortcut-settings");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&base)
        .map_err(|e| e.to_string())?;
    let metadata = fs::symlink_metadata(&base).map_err(|e| e.to_string())?;
    if !metadata.is_dir()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err("Unsafe shortcut transaction directory".into());
    }
    Ok(base)
}
fn configuration() -> Result<PathBuf> {
    env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|_| env::var("HOME").map(|p| PathBuf::from(p).join(".config")))
        .map(|p| p.join("lumen-desktop"))
        .map_err(|_| "Configuration directory is unavailable".into())
}
struct Snapshot {
    catalog: Value,
    registry: Value,
    generation: String,
    runtime: Option<Value>,
    runtime_error: String,
}

mod transaction;
mod validation;
use transaction::edit;
fn check_schema(catalog: &Value, registry: &Value) -> Result<()> {
    if catalog["version"] != 1
        || !catalog["editable"].is_boolean()
        || !catalog["bindings"].is_array()
        || registry["version"] != 1
        || registry["valid"] != true
        || !registry["bindings"].is_array()
    {
        return Err("Configured shortcuts are invalid; editing is unavailable".into());
    }
    Ok(())
}
fn snapshot() -> Result<Snapshot> {
    let config = configuration()?;
    let (catalog_bytes, catalog) = read(&config.join("shortcut-editor.json"))?;
    let (registry_bytes, registry) = read(&config.join("shortcuts.json"))?;
    check_schema(&catalog, &registry)?;
    let expected = PathBuf::from(
        catalog["registrySource"]
            .as_str()
            .ok_or("Shortcut generation identity is missing")?,
    );
    if !expected.starts_with("/nix/store") || read(&expected)?.0 != registry_bytes {
        return Err(
            "Shortcut configuration is between generations; wait for publication to finish".into(),
        );
    }
    let mut digest = Sha256::new();
    digest.update((catalog_bytes.len() as u64).to_le_bytes());
    digest.update(catalog_bytes);
    digest.update(registry_bytes);
    let (runtime, runtime_error) = match runtime::confirmed(&expected) {
        Ok(value) => (Some(value), String::new()),
        Err(error) => (None, error),
    };
    digest.update(serde_json::to_vec(&runtime).map_err(|e| e.to_string())?);
    Ok(Snapshot {
        catalog,
        registry,
        generation: format!("{:x}", digest.finalize()),
        runtime,
        runtime_error,
    })
}
fn status(s: &Snapshot) -> Value {
    let confirmed = s.runtime.is_some();
    json!({
        "available": true,
        "configuredEditable": s.catalog["editable"],
        "editable": s.catalog["editable"] == true && confirmed,
        "runtimeConfirmed": confirmed,
        "runtimeDetail": s.runtime_error,
        "generation": s.generation,
        "bindings": s.catalog["bindings"],
        "boundary": "Owned default-mode symbol bindings only. Raw compositor configuration, \
            runtime changes, keycodes and undeclared application shortcuts are not covered."
    })
}
fn transaction_lock() -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(directory()?.join("transaction.lock"))
        .map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.nlink() != 1
        || metadata.mode() & 0o7777 != 0o600
    {
        return Err("Unsafe shortcut transaction lock".into());
    }
    if file.try_lock().is_err() {
        return Err("Another shortcut transaction is in progress; retry after it finishes".into());
    }
    Ok(file)
}
fn run() -> Result<Value> {
    let mut input = String::new();
    std::io::BufReader::new(std::io::stdin().take(65537))
        .read_line(&mut input)
        .map_err(|e| e.to_string())?;
    if input.len() > 65536 {
        return Err("Shortcut request is too large".into());
    }
    let request: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let object = request
        .as_object()
        .ok_or("Shortcut request must be an object")?;
    if object
        .keys()
        .any(|key| !["action", "id", "chord", "generation"].contains(&key.as_str()))
    {
        return Err("Unknown shortcut request field".into());
    }
    let _lock = transaction_lock()?;
    let snapshot = snapshot()?;
    if request["action"] == "status" {
        Ok(status(&snapshot))
    } else {
        edit(&request, &snapshot)
    }
}
fn main() {
    process::install_interrupts();
    // Children inherit only the pinned package PATH supplied by the session wrapper.
    match run() {
        Ok(value) => println!("{value}"),
        Err(error) => {
            let mut value = snapshot()
                .map(|s| status(&s))
                .unwrap_or(json!({"available":false,"editable":false,"bindings":[]}));
            value["error"] = json!(error);
            if transaction_lock().is_err() {
                value["editable"] = json!(false);
            }
            println!("{value}");
            std::process::exit(1);
        }
    }
}
