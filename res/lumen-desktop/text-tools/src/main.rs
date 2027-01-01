use serde_json::{Value, json};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, String>;
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn signal_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

mod dictation;
mod editing;
mod menu;
mod preferences;
mod process;
mod speech;
#[cfg(test)]
mod tests;
use dictation::dictation;
use menu::menu;
use preferences::{set_section, settings};
use process::{command, output};
use speech::stop;
fn language(value: Option<&str>) -> Result<&str> {
    let value = value.unwrap_or("en_GB");
    if ["en_GB", "en_US"].contains(&value) {
        Ok(value)
    } else {
        Err("Choose English (United Kingdom) or English (United States)".into())
    }
}
fn required<'a>(data: &'a Value, key: &str) -> Result<&'a str> {
    data[key].as_str().ok_or(format!("Missing {key}"))
}
fn runtime() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?,
    ))
}
fn text(data: &Value) -> Result<&str> {
    let value = required(data, "text")?;
    if value.is_empty() || value.chars().count() > 16384 {
        return Err("Enter between 1 and 16,384 characters".into());
    }
    Ok(value)
}
fn context(data: &Value) -> Result<Value> {
    let helper = env::var("LUMEN_CONTEXT_TOOLS").unwrap_or_else(|_| "lumen-context-tools".into());
    return serde_json::from_slice(&command(
        &helper,
        &[],
        Some(format!("{data}\n").as_bytes()),
        Duration::from_secs(75),
    )?)
    .map_err(|e| e.to_string());
}
fn handle(data: &Value) -> Result<Value> {
    dispatch(data, preferences::state_path)
}
fn dispatch(data: &Value, path: impl FnOnce() -> Result<PathBuf>) -> Result<Value> {
    let action = required(data, "action")?;
    if ["spelling", "learn", "detect", "copy", "ocr"].contains(&action) {
        return context(data);
    }
    if action.starts_with("dictation-") {
        return dictation(action);
    }
    match action {
        "status" | "automatic-replacements" | "language" => preferences::options(action, data),
        "save-shortcut" => menu::save_shortcut(data),
        "selection" => Ok(json!({"text":editing::selection()?})),
        "save" => preferences::save(data, path),
        "delete" => preferences::delete(data, path),
        "menu" => menu(required(data, "path")?, None),
        "stop" => {
            stop("lumen-text-speech.service");
            Ok(json!({"ok":true}))
        }

        "lookup" => editing::lookup(data),
        "speak" => speech::speak(data),
        "insert" => editing::insert(data),
        _ => Err("Unknown text action".into()),
    }
}
fn main() {
    // SAFETY: umask takes a scalar mask before any speech or editing work starts.
    unsafe {
        libc::umask(0o077);
    }
    let args: Vec<String> = env::args().collect();
    let result: Result<Option<Value>> = match args.get(1).map(String::as_str) {
        Some("speech-worker") => speech::worker(&args),
        Some("slot") => args
            .get(2)
            .ok_or("Missing slot".to_owned())
            .and_then(|slot| {
                let settings = settings()?;
                let item = &settings["menuShortcuts"][slot];
                if item.is_null() {
                    Ok(None)
                } else {
                    menu(required(item, "path")?, Some(required(item, "app")?)).map(|_| None)
                }
            }),
        Some("menu") => args
            .get(2)
            .ok_or("Missing menu path".to_owned())
            .and_then(|path| menu(path, None).map(|_| None)),
        _ => {
            let mut input = String::new();
            std::io::stdin()
                .read_to_string(&mut input)
                .map_err(|e| e.to_string())
                .and_then(|_| serde_json::from_str::<Value>(&input).map_err(|e| e.to_string()))
                .and_then(|data| handle(&data))
                .map(Some)
        }
    };
    match result {
        Ok(Some(value)) => println!("{value}"),
        Ok(None) => (),
        Err(error) => {
            if args.len() > 1 {
                eprintln!("{error}");
                std::process::exit(1);
            }
            println!("{}", json!({"error":error}));
        }
    }
}
