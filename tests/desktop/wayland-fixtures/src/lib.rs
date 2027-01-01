//! Interactive native protocol clients for disposable nested compositor fixtures.
use std::{
    error::Error,
    fs::File,
    io::{self, Write},
    os::fd::AsFd,
};
use wayland_client::{
    Connection, QueueHandle, WEnum, delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
};
use wayland_protocols::{
    wp::pointer_constraints::zv1::client::{
        zwp_confined_pointer_v1 as confined, zwp_locked_pointer_v1 as locked,
        zwp_pointer_constraints_v1 as constraints,
    },
    xdg::{
        dialog::v1::client::{xdg_dialog_v1, xdg_wm_dialog_v1},
        shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
    },
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Handle = QueueHandle<State>;
type Queue = wayland_client::EventQueue<State>;
mod commands;
mod dispatch;
mod globals;
mod input;
mod windows;
struct Window {
    surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    top: xdg_toplevel::XdgToplevel,
}
#[derive(Default)]
struct State {
    relationships: bool,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm: Option<xdg_wm_base::XdgWmBase>,
    dialogs: Option<xdg_wm_dialog_v1::XdgWmDialogV1>,
    constraints: Option<constraints::ZwpPointerConstraintsV1>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    focus: Option<usize>,
    dialog: Option<xdg_dialog_v1::XdgDialogV1>,
    locked: Option<locked::ZwpLockedPointerV1>,
    confined: Option<confined::ZwpConfinedPointerV1>,
    windows: [Option<Window>; 4],
    buffer: Option<wl_buffer::WlBuffer>,
}
impl State {
    fn geometry(&self) -> (i32, i32, u32, wl_shm::Format) {
        if self.relationships {
            (320, 240, 0xff597a91, wl_shm::Format::Argb8888)
        } else {
            (400, 300, 0xff303840, wl_shm::Format::Xrgb8888)
        }
    }
    fn allocate(&mut self, q: &Handle) -> Result<()> {
        let (w, h, color, format) = self.geometry();
        let mut file = File::from(rustix::fs::memfd_create(
            "lumen-window-fixture",
            rustix::fs::MemfdFlags::CLOEXEC,
        )?);
        file.write_all(&color.to_ne_bytes().repeat(usize::try_from(w * h)?))?;
        let pool = self
            .shm
            .as_ref()
            .ok_or("missing shared memory")?
            .create_pool(file.as_fd(), w * h * 4, q, ());
        self.buffer = Some(pool.create_buffer(0, w, h, w * 4, format, q, ()));
        pool.destroy();
        Ok(())
    }
    fn check(&self) -> Result<()> {
        if self.relationships && self.dialogs.is_none() {
            return Err("missing dialog protocol".into());
        }
        if !self.relationships && self.constraints.is_none() {
            return Err("missing pointer constraints".into());
        }
        if !self.relationships && self.pointer.is_none() {
            eprintln!("no pointer capability");
            std::process::exit(5);
        }
        Ok(())
    }
    fn start(&mut self, queue: &mut Queue) -> Result<()> {
        let q = queue.handle();
        self.check()?;
        self.allocate(&q)?;
        if self.relationships {
            for i in 0..4 {
                self.relationship_window(&q, i)?;
            }
            queue.roundtrip(self)?;
            queue.roundtrip(self)?;
            self.window(2)?.top.set_parent(Some(&self.window(0)?.top));
            queue.roundtrip(self)?;
            println!("ready");
        } else {
            self.constraint_window(&q, std::env::args().nth(1).as_deref())?;
            queue.roundtrip(self)?;
        }
        Ok(())
    }
}

fn start(relationships: bool) -> Result<()> {
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue();
    let mut state = State {
        relationships,
        ..State::default()
    };
    conn.display().get_registry(&queue.handle(), ());
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    state.start(&mut queue)?;
    commands::serve(&conn, &mut queue, &mut state)
}
pub fn run(relationships: bool) {
    if let Err(error) = start(relationships) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

type ClientState = State;
use dispatch::FixtureEvent;
