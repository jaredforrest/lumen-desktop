//! Private, opt-in recent queries with generation fencing for queued requests.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;
const LIMIT: usize = 20;
const MAX_QUERY: usize = 512;

mod storage;
use storage::{generation, read, write};
fn settings() -> Result<Value> {
    if let Some(path) = env::var_os("LUMEN_NIX_SETTINGS_ACTIVE") {
        return serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string());
    }
    let binary = env::var("LUMEN_NIX_SETTINGS_BIN").unwrap_or_else(|_| "lumen-nix-settings".into());
    let output = Command::new(binary)
        .arg("read")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Nix settings are unavailable".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

fn record(
    request: &serde_json::Map<String, Value>,
    values: &mut Vec<String>,
    path: &Path,
) -> Result<()> {
    let query = request
        .get("query")
        .and_then(Value::as_str)
        .ok_or("A query string is required")?
        .trim();
    if query.chars().count() > MAX_QUERY || query.chars().any(|c| c < ' ') {
        return Err("Query cannot be saved to history".into());
    }
    if !query.is_empty() {
        values.retain(|old| old != query);
        values.insert(0, query.to_owned());
        values.truncate(LIMIT);
        write(path, &json!(values))?;
    }
    Ok(())
}
fn clear(epoch: &Path, path: &Path, allowed: bool) -> Result<Value> {
    let current = generation()?;
    write(epoch, &json!(current))?;
    if path.exists() || fs::symlink_metadata(path).is_ok() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    return Ok(json!({"enabled":allowed,"queries":[],"generation":current}));
}
fn handle(data: &Value) -> Result<Value> {
    let request = data
        .as_object()
        .ok_or("A search-history request is required")?;
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or("Unsupported search-history action")?;
    if !["list", "record", "clear"].contains(&action) {
        return Err("Unsupported search-history action".into());
    }
    let (root, _lock) = storage::lock_history()?;
    let allowed = settings()?["search"]["queryHistory"] == true;
    let path = root.join("queries.json");
    let epoch = root.join("generation.json");
    let current = storage::current_generation(&epoch)?;
    if action == "clear" || !allowed {
        return clear(&epoch, &path, allowed);
    }
    let mut values = read(&path)?;
    if action == "record" {
        if request.get("generation").and_then(Value::as_str) != Some(&current) {
            return Ok(
                json!({"enabled":allowed,"queries":values,"generation":current,"retired":true}),
            );
        }
        record(request, &mut values, &path)?;
    }
    Ok(json!({"enabled":allowed,"queries":values,"generation":current}))
}

fn main() {
    let mut input = String::new();
    let result = std::io::stdin()
        .take(65537)
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            if input.len() > 65536 {
                Err("Search-history request is too large".into())
            } else {
                Ok(())
            }
        })
        .and_then(|_| serde_json::from_str::<Value>(&input).map_err(|e| e.to_string()))
        .and_then(|value| handle(&value));
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => {
            println!("{}", json!({"error":error}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generation_is_lowercase_hex() {
        let value = generation().unwrap();
        assert_eq!(value.len(), 64);
        assert!(
            value
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }
}
