//! Installed Rust 2024 Files JSON-lines command for the QML surface.
use chrono::{DateTime, Local, Utc};
use gio::prelude::{FileExt, MountExt, VolumeExt, VolumeMonitorExt};
use lumen_file_surfaces::{
    captured::{Captured, Facts},
    files,
    line_service::LineService,
};
use notify::{RecursiveMode, Watcher as _};
use serde_json::{Value, json};
use std::env;
use std::ffi::CString;
use std::fs;
use std::io::{self, BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

fn required<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    request[key]
        .as_str()
        .ok_or_else(|| format!("Missing {key}"))
}

#[path = "files/dispatch.rs"]
mod dispatch;
#[path = "files/helpers.rs"]
mod helpers;
#[path = "files/info.rs"]
mod info;
#[path = "files/local.rs"]
mod local;
#[path = "files/volumes.rs"]
mod volumes;
#[path = "files/watch.rs"]
mod watch;
use watch::WatchState;
struct Service {
    tags: Mutex<LineService>,
    rename: Mutex<LineService>,
    actions: Captured,
    watch: Mutex<WatchState>,
    latest_list: Mutex<Value>,
}

type Output = Arc<Mutex<io::Stdout>>;

fn emit(output: &Output, value: &Value) {
    if let Ok(mut writer) = output.lock() {
        let _ = writeln!(writer, "{value}");
        let _ = writer.flush();
    }
}

fn next_line(input: &mut impl BufRead) -> io::Result<Option<Option<Vec<u8>>>> {
    let mut bytes = Vec::new();
    let mut oversized = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return if bytes.is_empty() && !oversized {
                Ok(None)
            } else {
                Ok(Some((!oversized).then_some(bytes)))
            };
        }
        let count = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |position| position + 1);
        let ended = available[count - 1] == b'\n';
        if bytes.len() + count > 65_537 {
            oversized = true;
        }
        if !oversized {
            bytes.extend_from_slice(&available[..count]);
        }
        input.consume(count);
        if ended {
            return Ok(Some((!oversized).then_some(bytes)));
        }
    }
}

impl Service {
    fn new(output: Output) -> Result<Self, String> {
        Ok(Self {
            tags: Mutex::new(LineService::new(
                env::var("LUMEN_FILE_TAGS_BIN").unwrap_or_else(|_| "lumen-file-tags".into()),
            )),
            rename: Mutex::new(LineService::new(
                env::var("LUMEN_BATCH_RENAME_BIN").unwrap_or_else(|_| "lumen-batch-rename".into()),
            )),
            actions: Captured::new().map_err(|error| error.to_string())?,
            watch: Mutex::new(WatchState::new(output)),
            latest_list: Mutex::new(Value::Null),
        })
    }
}
fn main() {
    let output: Output = Arc::new(Mutex::new(io::stdout()));
    let service = match Service::new(output.clone()) {
        Ok(service) => Arc::new(service),
        Err(error) => {
            emit(&output, &json!({"error":error}));
            return;
        }
    };
    let mut input = io::stdin().lock();
    let mut workers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    while let Ok(Some(line)) = next_line(&mut input) {
        let request = match line {
            Some(line) => match serde_json::from_slice::<Value>(&line) {
                Ok(request) if request.is_object() => Some(request),
                _ => None,
            },
            _ => None,
        };
        let Some(request) = request else {
            emit(&output, &json!({"error":"Invalid request"}));
            continue;
        };
        let mut index = 0;
        while index < workers.len() {
            if workers[index].is_finished() {
                let _ = workers.remove(index).join();
            } else {
                index += 1;
            }
        }
        if workers.len() >= 4 {
            emit(
                &output,
                &json!({"id":request["id"],"action":request["action"],"error":"The Files service is busy"}),
            );
            continue;
        }
        if request["action"] == "list" {
            *service.latest_list.lock().unwrap() = request["id"].clone();
        }
        let output = output.clone();
        let service = service.clone();
        workers.push(thread::spawn(move || {
            let mut result = service
                .handle(&request)
                .unwrap_or_else(|error| json!({"error":error}));
            if let Some(object) = result.as_object_mut() {
                object.insert("id".into(), request["id"].clone());
                object.insert("action".into(), request["action"].clone());
            }
            emit(&output, &result);
        }));
    }
    for worker in workers {
        let _ = worker.join();
    }
}
