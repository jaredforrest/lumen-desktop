//! Disposable actual XDG fullscreen/output/dialog requests, never a host client.
use serde_json::json;
use std::{
    error::Error,
    fs::File,
    io::{Read, Write},
    os::fd::{AsFd, AsRawFd},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, QueueHandle, delegate_noop,
    protocol::{wl_buffer, wl_compositor, wl_output, wl_registry, wl_shm, wl_shm_pool, wl_surface},
};
use wayland_protocols::xdg::{
    dialog::v1::client::{xdg_dialog_v1, xdg_wm_dialog_v1},
    shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Row {
    surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    top: xdg_toplevel::XdgToplevel,
}
#[derive(Default)]
struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm: Option<xdg_wm_base::XdgWmBase>,
    dialogs: Option<xdg_wm_dialog_v1::XdgWmDialogV1>,
    outputs: Vec<(u32, wl_output::WlOutput, Option<String>)>,
    rows: Vec<Row>,
    dialog: Option<xdg_dialog_v1::XdgDialogV1>,
    buffer: Option<wl_buffer::WlBuffer>,
    fullscreen: bool,
    configures: u32,
    error: Option<String>,
}
fn run() -> Result<()> {
    let fixed = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("fixed") => true,
        _ => return Err("Unknown client argument".into()),
    };
    let connection = Connection::connect_to_env()?;
    let mut queue = connection.new_event_queue();
    let qh = queue.handle();
    let mut state = State::default();
    connection.display().get_registry(&qh, ());
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    if let Some(error) = state.error.take() {
        return Err(error.into());
    }
    let _file = buffer::allocate(&mut state, &qh)?;
    state.window(
        &qh,
        0,
        WindowOptions {
            fixed,
            modal: false,
        },
        "org.example.ProjectionProtocol",
    )?;
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    println!(
        "{}",
        json!({"ready":true,"pid":std::process::id(),
                "outputs":state.outputs.iter().map(|(_,_,name)|name.clone()).collect::<Vec<_>>()})
    );
    std::io::stdout().flush()?;
    events::serve(&connection, &mut queue, &mut state, &qh)
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Projection protocol client: {error}");
        std::process::exit(1);
    }
}
mod buffer;
mod commands;
#[derive(Default)]
struct WindowOptions {
    fixed: bool,
    modal: bool,
}
mod dispatch;
mod events;

type ClientState = State;
#[path = "../../wayland-fixtures/src/dispatch.rs"]
mod event_dispatch;
use event_dispatch::FixtureEvent;

mod descriptors;
