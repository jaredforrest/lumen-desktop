use lumen_clipboard_history::{History, MAX_BYTES, Result, process_identity};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

mod observer;

use observer::watch;
fn service(action: &str, required: bool) -> Result<()> {
    let systemctl =
        std::env::var_os("LUMEN_CLIPBOARD_SYSTEMCTL").unwrap_or_else(|| "systemctl".into());
    let status = Command::new("timeout")
        .arg("8")
        .arg(systemctl)
        .args(["--user", action, "lumen-clipboard-history.service"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| error.to_string())?;
    if required && !status.success() {
        return Err("Clipboard integration is unavailable".into());
    }
    Ok(())
}

fn copy(text: &str) -> Result<()> {
    let mut child = Command::new("timeout")
        .args(["5", "wl-copy", "--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    if !child.wait().map_err(|error| error.to_string())?.success() {
        return Err("Clipboard copy failed".into());
    }
    Ok(())
}

fn ingest(store: &History) -> Result<Value> {
    if !store.enabled() {
        return Ok(json!({"recorded":false}));
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let types = Command::new("timeout")
        .args(["3", "wl-paste", "--list-types"])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    let sensitive = !types.status.success()
        || matches!(
            std::env::var("CLIPBOARD_STATE").ok().as_deref(),
            Some("sensitive" | "clear" | "nil")
        )
        || [
            b"x-kde-passwordManagerHint".as_slice(),
            b"application/x-keepassxc".as_slice(),
        ]
        .iter()
        .any(|marker| {
            types
                .stdout
                .windows(marker.len())
                .any(|window| window == *marker)
        });
    let text = std::str::from_utf8(&bytes).ok();
    store.ingest(text, sensitive, None, None)
}

fn enable(store: &History) -> Result<Option<Value>> {
    let new = !store.enabled();
    store.set_enabled(true)?;
    let result = (|| -> Result<()> {
        if new {
            service("stop", true)?;
        }
        service("start", true)?;
        if store.enabled() && !store.await_observer() {
            return Err("Clipboard observer unavailable".into());
        }
        Ok(())
    })();
    if result.is_err() {
        store.set_enabled(false)?;
        return Err("Clipboard integration is unavailable; history remains disabled".into());
    }
    store.status().map(Some)
}

fn clear(store: &History) -> Result<Option<Value>> {
    let enabled = store.enabled();
    let result = (|| -> Result<Value> {
        if enabled {
            service("stop", true)?;
        }
        store.clear()?;
        if enabled && store.enabled() {
            service("start", true)?;
        }
        if enabled && store.enabled() {
            store.await_observer();
        }
        store.status()
    })();
    match result {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            store.set_enabled(false)?;
            store.clear()?;
            Err("Clipboard collection unavailable; history cleared and disabled".into())
        }
    }
}
fn action(store: &History, args: &[String]) -> Result<Option<Value>> {
    match args
        .first()
        .map(String::as_str)
        .ok_or("Clipboard action required")?
    {
        "status" => store.status().map(Some),
        "list" => {
            let query = args
                .windows(2)
                .find(|pair| pair[0] == "--query")
                .map(|pair| pair[1].as_str())
                .unwrap_or("");
            store.list(query).map(Some)
        }

        "enable" => enable(store),
        "clear" => clear(store),
        "disable" => {
            let result = store.set_enabled(false)?;
            let _ = service("stop", false);
            Ok(Some(result))
        }
        "copy" => store
            .copy(
                args.get(1)
                    .map(String::as_str)
                    .ok_or("Clipboard item required")?,
                copy,
            )
            .map(Some),
        "ingest" => ingest(store).map(Some),
        "watch" => watch(store),
        _ => Err("Unsupported clipboard action".into()),
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let result = History::from_env().and_then(|store| action(&store, &args));
    match result {
        Ok(Some(value)) => println!("{value}"),
        Ok(None) => (),
        Err(_) => {
            let mut state = History::from_env()
                .and_then(|store| store.status())
                .unwrap_or_else(|_| json!({"entries":[]}));
            state["error"] = json!("Clipboard operation unavailable; retry or disable history");
            println!("{state}");
            std::process::exit(1);
        }
    }
}
