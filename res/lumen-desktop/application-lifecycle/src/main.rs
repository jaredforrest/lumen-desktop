use lumen_application_lifecycle::cooperative::Cooperative;
use lumen_application_lifecycle::session::SessionEnd;
use lumen_application_lifecycle::{
    Lifecycle, ObservationStore, Result, epoch, receive, send, window_nodes,
};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn emit(
    available: bool,
    lifecycle: &Lifecycle,
    session: &SessionEnd,
    store: &mut Option<ObservationStore>,
    last: &mut Option<String>,
    error: &str,
    result: Option<Value>,
) {
    let mut error = error.to_owned();
    let mut recovery = false;
    if available {
        if let Some(store) = store {
            match store.save_complete(
                &lifecycle.records(),
                &lifecycle.activation_history,
                &lifecycle.window_history,
            ) {
                Ok(()) => recovery = true,
                Err(_) => {
                    let _ = store.invalidate();
                    error =
                        "Application observations could not be saved for shell recovery.".into();
                }
            }
        }
    }
    let observation = if available && lifecycle.native_guard_available {
        lifecycle.native_observation()
    } else {
        None
    };
    let mut value = json!({"nativeObservation":observation,"available":available,"applications":if available{
                lifecycle.rows()}else{Vec::new()},"activationHistory":if available{lifecycle.activation_history.order()}
            else{Vec::new()},"nativeGuardAvailable":available&&lifecycle.native_guard_available,
            "nativeWindows":if available&&lifecycle.native_guard_available{lifecycle.window_history.captures(lifecycle)}
            else{Vec::new()},"nativeCoverageComplete":available&&lifecycle.native_guard_available&&
                lifecycle.native_coverage_complete,"nativeFocused":if available{lifecycle.current_source_focus.clone()}
            else{Value::Null},"sessionEpoch":if available{lifecycle.epoch.clone()}
            else{None},"error":error,"recoveryAvailable":recovery,"session":session.state()});
    if let Some(result) = result {
        value["result"] = result;
    }
    if let Ok(encoded) = serde_json::to_string(&value) {
        if last.as_ref() != Some(&encoded) {
            println!("{encoded}");
            let _ = std::io::stdout().flush();
            *last = Some(encoded);
        }
    }
}
fn refresh(
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    store: &mut Option<ObservationStore>,
    last: &mut Option<String>,
) -> Result<Vec<Value>> {
    let nodes = sample_until(
        query,
        path,
        expected,
        lifecycle,
        session,
        protocol,
        Instant::now() + Duration::from_secs(5),
    )?;
    emit(true, lifecycle, session, store, last, "", None);
    Ok(nodes)
}
fn sample_until(
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    deadline: Instant,
) -> Result<Vec<Value>> {
    let tree = lumen_application_lifecycle::events::tree(query, deadline)?;
    if epoch(path)? != expected {
        return Err("Compositor session changed".into());
    }
    let nodes = window_nodes(&tree)?;
    lifecycle.refresh(expected, &nodes);
    session.tick(&nodes, lifecycle, protocol);
    Ok(nodes)
}
// None means compositor shutdown; errors retire the observer before dispatch.
fn pending(
    events: &mut UnixStream,
    nodes: &mut Vec<Value>,
    query: &mut UnixStream,
    path: &PathBuf,
    expected: &str,
    lifecycle: &mut Lifecycle,
    session: &mut SessionEnd,
    protocol: &Cooperative,
    store: &mut Option<ObservationStore>,
) -> Result<Option<bool>> {
    let deadline = Instant::now() + Duration::from_millis(250);
    let batch = lumen_application_lifecycle::events::drain(events)?;
    let any = !batch.is_empty();
    for (kind, event) in batch {
        if kind == 0x8000_0006 {
            if let Some(store) = store {
                store.save(&[])?;
            }
            return Ok(None);
        }
        let window_event = lumen_application_lifecycle::events::window_event(kind)?;
        if window_event {
            lifecycle.inventory.observe_event(&event);
            lifecycle.observe(&event["container"]);
        } else {
            lifecycle.inventory.observe_scope_event();
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("Event processing budget exhausted".into());
        }
        // Keep every invalidation, sample and focus receipt ordered, but do not
        // repeat durable journal fsync/publication inside the sampling budget.
        // The enclosing observation/action emits once after the whole batch.
        let updated = sample_until(
            query, path, expected, lifecycle, session, protocol, deadline,
        );
        *nodes = updated?;
        if window_event {
            lifecycle.observe_focus_event(&event);
        }
        if Instant::now() >= deadline {
            return Err("Event processing budget exhausted".into());
        }
    }
    Ok(Some(any))
}
mod activation;
mod commands;
mod observer;
fn watch() -> Result<()> {
    let mut lifecycle = Lifecycle::default();
    lifecycle.bind_shell_owner(unsafe { libc::getppid() } as u32);
    let protocol = Cooperative;
    let mut session = SessionEnd::new(unsafe { libc::getppid() } as u32);
    let mut store: Option<ObservationStore> = None;
    let mut last = None;
    emit(false, &lifecycle, &session, &mut store, &mut last, "", None);
    let result = observer::observe(
        &mut lifecycle,
        &mut session,
        &protocol,
        &mut store,
        &mut last,
    );
    if result.is_err() {
        emit(
            false,
            &lifecycle,
            &session,
            &mut store,
            &mut last,
            "Application lifecycle observation is unavailable; window-based state remains available.",
            None,
        );
    }
    session.cancel();
    lifecycle.close();
    result
}
fn main() {
    if let Err(error) = watch() {
        eprintln!(
            "Application observer retired: {}",
            error.chars().take(256).collect::<String>()
        );
    }
}
#[cfg(test)]
mod pending_tests;
