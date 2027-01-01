//! Preserve the actual closed foreign resource for a post-closure identity read.
use serde_json::json;
use std::{
    env,
    error::Error,
    fs,
    os::fd::{AsFd, AsRawFd},
    path::PathBuf,
    time::{Duration, Instant},
};
use wayland_client::{Connection, QueueHandle, WEnum, protocol::wl_registry};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1 as handle, zwlr_foreign_toplevel_manager_v1 as foreign,
};
mod identity {
    use wayland_client;
    use wayland_protocols_wlr::foreign_toplevel::v1::client::*;
    pub mod __interfaces {
        use wayland_protocols_wlr::foreign_toplevel::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocol.xml");
}
use identity::{
    lumen_toplevel_identity_manager_v1 as bridge, lumen_toplevel_identity_reply_v1 as reply,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Row {
    handle: handle::ZwlrForeignToplevelHandleV1,
    identifier: Option<String>,
    requested: bool,
}
#[derive(Clone)]
struct Request {
    handle: handle::ZwlrForeignToplevelHandleV1,
    inert: bool,
}
struct State {
    manager: Option<bridge::LumenToplevelIdentityManagerV1>,
    rows: Vec<Row>,
    target: String,
    ready: bool,
    closed: bool,
    inert_result: Option<bool>,
    error: Option<String>,
}
impl State {
    fn request_initial(&mut self, qh: &QueueHandle<Self>) {
        if let Some(manager) = &self.manager {
            for row in &mut self.rows {
                if !row.requested {
                    manager.resolve(
                        &row.handle,
                        qh,
                        Request {
                            handle: row.handle.clone(),
                            inert: false,
                        },
                    );
                    row.requested = true;
                }
            }
        }
    }
}
fn run() -> Result<()> {
    let (target, output) = arguments()?;
    let connection = Connection::connect_to_env()?;
    let mut queue = connection.new_event_queue();
    let qh = queue.handle();
    connection.display().get_registry(&qh, ());
    let mut state = State {
        manager: None,
        rows: vec![],
        target: target.clone(),
        ready: false,
        closed: false,
        inert_result: None,
        error: None,
    };
    let deadline = Instant::now() + Duration::from_secs(25);
    let mut published = false;
    loop {
        queue.dispatch_pending(&mut state)?;
        if let Some(error) = &state.error {
            return Err(error.clone().into());
        }
        if state.ready && !published {
            fs::write(
                output.join("ready.json"),
                serde_json::to_vec_pretty(
                    &json!({"ready":true,"identifier":target,"pid":std::process::id(),
                            "scope":"Exact identifier from an actual per-connection foreign handle"}),
                )?,
            )?;
            published = true;
        }
        if let Some(passed) = state.inert_result {
            return finish(&output, &target, &state, passed);
        }
        if Instant::now() >= deadline {
            return Err("Timed out waiting for exact owned resource closure".into());
        }
        poll(&connection, &queue)?;
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("FAIL actual identity wire: {error}");
        std::process::exit(1);
    }
}
mod dispatch;

fn arguments() -> Result<(String, PathBuf)> {
    let mut args = env::args().skip(1);
    let target = args.next().ok_or("Expected exact target identifier")?;
    let output = PathBuf::from(args.next().ok_or("Expected disposable output directory")?);
    if args.next().is_some() {
        return Err("Unexpected argument".into());
    }
    fs::create_dir(&output)?;
    Ok((target, output))
}

fn poll(connection: &Connection, queue: &wayland_client::EventQueue<State>) -> Result<()> {
    connection.flush()?;
    if let Some(guard) = queue.prepare_read() {
        let mut fd = libc::pollfd {
            fd: connection.as_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: The one writable pollfd stays live for this bounded call.
        let result = unsafe { libc::poll(&mut fd, 1, 50) };
        if result < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if result > 0 {
            guard.read()?;
        }
    }
    Ok(())
}

fn finish(output: &std::path::Path, target: &str, state: &State, passed: bool) -> Result<()> {
    if !passed || !state.closed {
        return Err("Closed inert resource was accepted or malformed".into());
    }
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"identifier":target,"closed":true,"inertUnavailable":true,
                    "scope":
                        "Actual retained wlr resource resolved after its closed event; no proxy-ID/title/appId join"}),
        )?,
    )?;
    return Ok(());
}

type ClientState = State;
#[path = "../../wayland-fixtures/src/dispatch.rs"]
mod event_dispatch;
use event_dispatch::FixtureEvent;
