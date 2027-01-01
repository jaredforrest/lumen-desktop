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

struct Monitor {
    lifecycle: Lifecycle,
    session: SessionEnd,
    protocol: Cooperative,
    store: Option<ObservationStore>,
    last: Option<String>,
}
struct Compositor {
    events: UnixStream,
    query: UnixStream,
    path: PathBuf,
    identity: String,
    nodes: Vec<Value>,
}

impl Monitor {
    fn emit(&mut self, available: bool, error: &str, result: Option<Value>) {
        let Self {
            lifecycle,
            session,
            store,
            last,
            ..
        } = self;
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
                        error = "Application observations could not be saved for shell recovery."
                            .into();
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
    fn refresh(&mut self, live: &mut Compositor) -> Result<()> {
        self.sample_until(live, Instant::now() + Duration::from_secs(5))?;
        self.emit(true, "", None);
        Ok(())
    }

    fn sample_until(&mut self, live: &mut Compositor, deadline: Instant) -> Result<()> {
        let tree = lumen_application_lifecycle::events::tree(&mut live.query, deadline)?;
        if epoch(&live.path)? != live.identity {
            return Err("Compositor session changed".into());
        }
        let nodes = window_nodes(&tree)?;
        self.lifecycle.refresh(&live.identity, &nodes);
        self.session
            .tick(&nodes, &mut self.lifecycle, &self.protocol);
        live.nodes = nodes;
        Ok(())
    }
    // None means compositor shutdown; errors retire the observer before dispatch.
    fn pending(&mut self, live: &mut Compositor) -> Result<Option<bool>> {
        let deadline = Instant::now() + Duration::from_millis(250);
        let batch = lumen_application_lifecycle::events::drain(&mut live.events)?;
        let any = !batch.is_empty();
        for (kind, event) in batch {
            if kind == 0x8000_0006 {
                if let Some(store) = &mut self.store {
                    store.save(&[])?;
                }
                return Ok(None);
            }
            let window_event = lumen_application_lifecycle::events::window_event(kind)?;
            if window_event {
                self.lifecycle.inventory.observe_event(&event);
                self.lifecycle.observe(&event["container"]);
            } else {
                self.lifecycle.inventory.observe_scope_event();
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Event processing budget exhausted".into());
            }
            // Keep every invalidation, sample and focus receipt ordered, but do not
            // repeat durable journal fsync/publication inside the sampling budget.
            // The enclosing observation/action emits once after the whole batch.
            self.sample_until(live, deadline)?;
            if window_event {
                self.lifecycle.observe_focus_event(&event);
            }
            if Instant::now() >= deadline {
                return Err("Event processing budget exhausted".into());
            }
        }
        Ok(Some(any))
    }
}
mod activation;
mod commands;
mod observer;
fn watch() -> Result<()> {
    let mut lifecycle = Lifecycle::default();
    // SAFETY: getppid reads the kernel parent ID and has no pointer arguments.
    lifecycle.bind_shell_owner(unsafe { libc::getppid() } as u32);
    let mut monitor = Monitor {
        lifecycle,
        protocol: Cooperative,
        // SAFETY: getppid takes no arguments and samples the parent for this session.
        session: SessionEnd::new(unsafe { libc::getppid() } as u32),
        store: None,
        last: None,
    };
    monitor.emit(false, "", None);
    let result = monitor.observe();
    if result.is_err() {
        monitor.emit(
            false,
            "Application lifecycle observation is unavailable; window-based state remains available.",
            None,
        );
    }
    monitor.session.cancel();
    monitor.lifecycle.close();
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
