//! Transitional owned preview JSON-line command.
use lumen_file_surfaces::preview::PreviewSession;
use lumen_file_surfaces::wire::next_line;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Output = Arc<Mutex<io::Stdout>>;
struct Worker {
    capability: String,
    operation: String,
    cancel: Arc<AtomicBool>,
}
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_signal: i32) {
    STOP.store(true, Ordering::SeqCst);
}

fn install_stop_handler() {
    // SAFETY: the handler only stores to a lock-free atomic, and the action is
    // initialized before this process begins processing requests.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = stop as *const () as usize;
        action.sa_flags = 0;
        libc::sigemptyset(&mut action.sa_mask);
        libc::sigaction(libc::SIGTERM, &action, std::ptr::null_mut());
    }
}

fn emit(output: &Output, value: &Value) {
    if let Ok(mut output) = output.lock() {
        let _ = writeln!(output, "{value}");
        let _ = output.flush();
    }
}

fn action_worker(
    session: Arc<PreviewSession>,
    (id, request): (u64, Value),
    workers: Arc<Mutex<HashMap<u64, Worker>>>,
    output: Output,
    cancel: Arc<AtomicBool>,
) {
    let capability = request["capability"].as_str().unwrap_or("");
    let operation = request["operation"].as_str().unwrap_or("");
    let result = session.resource_action(
        capability,
        operation,
        (request["application"].as_str(), request["choice"].as_str()),
        &request["parameters"],
        &cancel,
    );
    let mut value = match result {
        Ok(value) => value,
        Err(error) => json!({"reason":error.reason,"error":error.message}),
    };
    value["id"] = json!(id);
    value["action"] = json!("resource-action");
    value["operation"] = json!(operation);
    value["capability"] = json!(capability);
    value["generation"] = json!(session.requests.generation());
    if let Ok(mut running) = workers.lock() {
        running.remove(&id);
    }
    emit(&output, &value);
}

#[path = "owned_preview/input.rs"]
mod input;
#[path = "owned_preview/response.rs"]
mod response;
fn start_action(
    (id, request): (u64, Value),
    workers: &Arc<Mutex<HashMap<u64, Worker>>>,
    session: &Arc<PreviewSession>,
    output: &Output,
    worker_threads: &mut Vec<std::thread::JoinHandle<()>>,
) -> Option<Value> {
    let Ok(mut running) = workers.lock() else {
        return Some(json!({
            "id":id, "action":"resource-action", "generation":session.requests.generation(),
            "capability":request["capability"], "operation":request["operation"],
            "reason":"provider_failure", "error":"Preview worker tracking is unavailable"
        }));
    };
    if running.is_empty() {
        let cancel = Arc::new(AtomicBool::new(false));
        running.insert(
            id,
            Worker {
                capability: request["capability"].as_str().unwrap_or("").to_owned(),
                operation: request["operation"].as_str().unwrap_or("").to_owned(),
                cancel: cancel.clone(),
            },
        );
        let session = session.clone();
        let workers = workers.clone();
        let output = output.clone();
        worker_threads.push(std::thread::spawn(move || {
            action_worker(session, (id, request), workers, output, cancel)
        }));
        return None;
    }
    Some(
        json!({"id":id,"action":"resource-action","generation":session.requests.generation(),
                "capability":request["capability"],"operation":request["operation"],"reason":"busy",
                "error":"Another preview action is still completing"}),
    )
}
fn main() {
    // SAFETY: Set only permission bits at process startup before serving previews.
    unsafe { libc::umask(0o077) };
    install_stop_handler();
    let Ok(session) = PreviewSession::new() else {
        return;
    };
    let session = Arc::new(session);
    let output: Output = Arc::new(Mutex::new(io::stdout()));
    emit(
        &output,
        &json!({"event":"ready","generation":session.requests.generation()}),
    );
    let mut input = io::stdin().lock();
    let mut capabilities = HashMap::new();
    let workers: Arc<Mutex<HashMap<u64, Worker>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut worker_threads = Vec::new();
    let mut window = input::Window::default();
    while !STOP.load(Ordering::SeqCst) {
        let Ok(Some(line)) = next_line(&mut input, 32_769) else {
            break;
        };
        let value = match window.parse(line, &session) {
            Err(error) => error,
            Ok((id, request)) if request["action"] == "resource-action" => {
                let Some(error) = start_action(
                    (id, request),
                    &workers,
                    &session,
                    &output,
                    &mut worker_threads,
                ) else {
                    continue;
                };
                error
            }
            Ok((id, request)) => response::response(&session, (id, &request), &mut capabilities, &workers),
        };
        emit(&output, &value);
    }
    // Shutdown may signal cancellation even if a worker interrupted an update.
    let running = workers.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for worker in running.values() {
        worker.cancel.store(true, Ordering::SeqCst);
    }
    drop(running);
    for thread in worker_threads {
        let _ = thread.join();
    }
    let _ = session.requests.close();
}
