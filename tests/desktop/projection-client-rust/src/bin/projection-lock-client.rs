//! Disposable real lock surfaces and pointer recipients; never handles credentials.
use serde_json::json;
use std::{
    error::Error,
    fs::File,
    io::{Read, Write},
    os::fd::{AsFd, AsRawFd, FromRawFd},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, QueueHandle, WEnum, delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
        wl_surface,
    },
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_surface_v1, ext_session_lock_v1,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Default)]
struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    manager: Option<ext_session_lock_manager_v1::ExtSessionLockManagerV1>,
    outputs: Vec<wl_output::WlOutput>,
    surfaces: Vec<wl_surface::WlSurface>,
    buffers: Vec<wl_buffer::WlBuffer>,
    files: Vec<File>,
    pointer: Option<wl_pointer::WlPointer>,
    configured: usize,
    locked: bool,
    failed: Option<String>,
}
impl State {
    fn paint(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        qh: &QueueHandle<Self>,
    ) -> Result<()> {
        if width == 0 || height == 0 || width > 4096 || height > 4096 || self.buffers.len() >= 16 {
            return Err("Lock surface bound".into());
        }
        let size = u64::from(width) * u64::from(height) * 4;
        let fd =
            unsafe { libc::memfd_create(c"lumen-disposable-lock".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        file.set_len(size)?;
        let chunk = [16u8, 20, 28, 255].repeat(4096);
        let mut left = size;
        while left > 0 {
            let count = usize::try_from(left.min(chunk.len() as u64))?;
            file.write_all(&chunk[..count])?;
            left -= count as u64;
        }
        let pool =
            self.shm
                .as_ref()
                .ok_or("shm")?
                .create_pool(file.as_fd(), i32::try_from(size)?, qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            width as i32 * 4,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        let surface = self.surfaces.get(index).ok_or("Lock surface index")?;
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, width as i32, height as i32);
        surface.commit();
        self.buffers.push(buffer);
        self.files.push(file);
        self.configured += 1;
        println!(
            "{}",
            json!({"configured":index,"width":width,"height":height})
        );
        std::io::stdout().flush()?;
        Ok(())
    }
}
fn run() -> Result<()> {
    let connection = Connection::connect_to_env()?;
    let mut queue = connection.new_event_queue::<State>();
    let qh = queue.handle();
    let mut state = State::default();
    let _registry = connection.display().get_registry(&qh, ());
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    if state.outputs.is_empty() || state.outputs.len() > 4 {
        return Err("Connected output required".into());
    }
    let lock = state
        .manager
        .as_ref()
        .ok_or("Lock manager missing")?
        .lock(&qh, ());
    let mut roles = Vec::new();
    for (index, output) in state.outputs.clone().iter().enumerate() {
        let surface = state
            .compositor
            .as_ref()
            .ok_or("Compositor missing")?
            .create_surface(&qh, ());
        roles.push(lock.get_lock_surface(&surface, output, &qh, index));
        state.surfaces.push(surface);
    }
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    events::ready(&mut state)?;
    events::serve(&connection, &mut queue, &mut state, &lock)
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Projection lock client: {error}");
        std::process::exit(1);
    }
}
#[path = "projection-lock-client/dispatch.rs"]
mod dispatch;
#[path = "projection-lock-client/events.rs"]
mod events;

type ClientState = State;
#[path = "../../../wayland-fixtures/src/dispatch.rs"]
mod event_dispatch;
use event_dispatch::FixtureEvent;
