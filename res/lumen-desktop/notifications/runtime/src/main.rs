use futures_util::StreamExt;
use lumen_notifications::lock::{LockAuthority, previews_allowed};
use lumen_notifications::{BUS, Core, Effects, Notify, PATH, Result, UI, monotonic};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;
use zbus::{
    Connection, interface,
    message::Header,
    zvariant::{OwnedValue, Structure, Value as DbusValue},
};

struct ServiceState {
    core: Core,
    lock: LockAuthority,
    signaled_lock: Value,
    instance: String,
    revision: u64,
    preview: String,
    host_locked: bool,
    preferences_checked: f64,
    preferences_dirty: bool,
    focus_published: Value,
}
#[path = "service/authority.rs"]
mod access;
use access::{authority, boot_time_ms};
#[derive(Clone)]
struct Notifications {
    state: Arc<Mutex<ServiceState>>,
}
#[derive(Clone)]
struct Ui {
    state: Arc<Mutex<ServiceState>>,
}
fn error(message: impl ToString) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(message.to_string())
}
fn sender(header: &Header<'_>) -> String {
    header
        .sender()
        .map(|name| name.to_string())
        .unwrap_or_default()
}
#[path = "service/bus.rs"]
mod bus;
#[path = "service/client.rs"]
mod client;
#[path = "service/image.rs"]
mod image;
#[path = "service/settings.rs"]
mod settings;
#[path = "service/state.rs"]
mod state;
#[path = "service/ui.rs"]
mod ui;
#[path = "service/watch.rs"]
mod watch;
use bus::emit;
use client::client;
use image::inline_image;
use settings::{policies, read_settings, set_settings};
async fn serve() -> Result<()> {
    // SAFETY: umask accepts a scalar file mask and borrows no memory.
    unsafe {
        libc::umask(0o077);
    }
    let state = env::var_os("LUMEN_NOTIFICATION_STATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_STATE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
                })
                .join("lumen-desktop/notifications")
        });
    let settings = read_settings()?;
    let core = Core::new(
        state,
        policies(&settings)?,
        env::var("LUMEN_INITIAL_DND").as_deref() == Ok("1"),
    )?;
    let state = Arc::new(Mutex::new(ServiceState::new(core, &settings)?));
    run(state).await
}
async fn run(state: Arc<Mutex<ServiceState>>) -> Result<()> {
    let conn = zbus::connection::Builder::session()
        .map_err(|e| e.to_string())?
        .name(BUS)
        .map_err(|e| e.to_string())?
        .serve_at(
            PATH,
            Notifications {
                state: state.clone(),
            },
        )
        .map_err(|e| e.to_string())?
        .serve_at(
            PATH,
            Ui {
                state: state.clone(),
            },
        )
        .map_err(|e| e.to_string())?
        .build()
        .await
        .map_err(|e| e.to_string())?;
    monitor(&conn, &state).await?;
    let mut timer = tokio::time::interval(std::time::Duration::from_millis(250));
    loop {
        timer.tick().await;
        let (effects, snapshot) = {
            let mut state = state.lock().await;
            let effects = state.tick()?;
            let snapshot = if effects.changed {
                Some(state.snapshot().to_string())
            } else {
                None
            };
            (effects, snapshot)
        };
        emit(&conn, effects, snapshot)
            .await
            .map_err(|e| e.to_string())?;
    }
}
#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("serve");
    let result = if mode == "serve" {
        serve().await
    } else {
        client(mode, args.get(1..).unwrap_or(&[])).await
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
#[cfg(test)]
#[path = "service/tests.rs"]
mod tests;
async fn monitor(conn: &Connection, state: &Arc<Mutex<ServiceState>>) -> Result<()> {
    let bus = zbus::Proxy::new(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|e| e.to_string())?;
    let mut owners = bus
        .receive_signal("NameOwnerChanged")
        .await
        .map_err(|e| e.to_string())?;
    let owner_state = state.clone();
    let owner_conn = conn.clone();
    tokio::spawn(async move {
        while let Some(message) = owners.next().await {
            if let Ok((name, old, new)) = message.body().deserialize::<(String, String, String)>() {
                if name.starts_with(':') && !old.is_empty() && new.is_empty() {
                    let (effects, snapshot) = {
                        let mut state = owner_state.lock().await;
                        let effects = state.core.owner_changed(&name);
                        let snapshot = if effects.changed {
                            Some(state.snapshot().to_string())
                        } else {
                            None
                        };
                        (effects, snapshot)
                    };
                    let _ = emit(&owner_conn, effects, snapshot).await;
                }
            }
        }
    });
    Ok(())
}
