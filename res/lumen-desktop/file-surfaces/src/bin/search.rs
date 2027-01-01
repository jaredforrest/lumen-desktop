use lumen_file_surfaces::preview::PreviewSession;
use lumen_file_surfaces::search::{Index, configured_roots};
use lumen_file_surfaces::wire::next_line;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

enum Event {
    Request(Value),
    Invalid,
    Dirty(PathBuf),
    Closed,
}

fn start_scan(index: &Arc<Index>, force: bool) {
    if index.begin_scan(force) {
        let index = index.clone();
        thread::spawn(move || index.scan());
    }
}
#[path = "search/dispatch.rs"]
mod dispatch;
#[path = "search/workers.rs"]
mod workers;
fn listen(tx: &mpsc::Sender<Event>, watch_rx: mpsc::Receiver<PathBuf>) {
    let watch_events = tx.clone();
    thread::spawn(move || {
        for path in watch_rx {
            if watch_events.send(Event::Dirty(path)).is_err() {
                break;
            }
        }
    });
    let input_events = tx.clone();
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Ok(Some(line)) = next_line(&mut input, 65_537) {
            let event = match line {
                Some(line) => match serde_json::from_slice::<Value>(&line) {
                    Ok(value) if value.is_object() => Event::Request(value),
                    _ => Event::Invalid,
                },
                None => Event::Invalid,
            };
            if input_events.send(event).is_err() {
                return;
            }
        }
        let _ = input_events.send(Event::Closed);
    });
}
fn serve(
    rx: mpsc::Receiver<Event>,
    index: Arc<Index>,
    session: Arc<PreviewSession>,
    capabilities: Arc<Mutex<HashMap<u64, String>>>,
    emit: Arc<dyn Fn(Value) + Send + Sync>,
) {
    let mut dirty = HashSet::new();
    let mut due: Option<Instant> = None;
    let mut workers: Vec<(bool, thread::JoinHandle<()>)> = Vec::new();
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Event::Request(request)) => {
                if !workers::submit(
                    &mut workers,
                    &index,
                    (&session, &capabilities),
                    request,
                    &emit,
                ) {
                    continue;
                }
            }
            Ok(Event::Invalid) => emit(json!({"error":"Invalid search request"})),
            Ok(Event::Dirty(directory)) => {
                dirty.insert(directory);
                if due.is_none() {
                    due = Some(Instant::now() + Duration::from_millis(350));
                }
            }
            Ok(Event::Closed) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if due.is_some_and(|time| Instant::now() >= time) {
            if index.is_scanning() {
                due = Some(Instant::now() + Duration::from_millis(500));
            } else {
                due = None;
                let pending = std::mem::take(&mut dirty);
                let index = index.clone();
                thread::spawn(move || index.refresh_dirty(pending));
            }
        }
    }
    index.close();
    for (_, worker) in workers {
        let _ = worker.join();
    }
    let _ = session.requests.close();
}
fn run() -> lumen_file_surfaces::search::Result<()> {
    // SAFETY: Set the private creation mask before accepting search requests.
    unsafe {
        libc::umask(0o077);
    }
    let emit: Arc<dyn Fn(Value) + Send + Sync> = Arc::new(|value| {
        let _ = writeln!(io::stdout().lock(), "{value}");
    });
    let cache = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("lumen-desktop/search/index.sqlite");
    let (tx, rx) = mpsc::channel::<Event>();
    let (watch_tx, watch_rx) = mpsc::channel::<PathBuf>();
    let session = Arc::new(PreviewSession::new().map_err(|error| error.to_string())?);
    let mut index = Index::new(configured_roots()?, cache, watch_tx, emit.clone())?;
    index.use_source_generation(session.generation.clone());
    let index = Arc::new(index);
    let capabilities = Arc::new(Mutex::new(HashMap::<u64, String>::new()));
    let mut ready = index.status();
    ready["event"] = json!("ready");
    ready["previewGeneration"] = json!(session.requests.generation());
    emit(ready);
    start_scan(&index, true);
    listen(&tx, watch_rx);
    serve(rx, index, session, capabilities, emit);
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
