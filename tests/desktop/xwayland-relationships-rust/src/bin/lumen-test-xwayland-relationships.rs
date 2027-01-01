//! Disposable acknowledged X11 protocol client, shared by relationship/projection tests.
use serde_json::json;
use std::error::Error;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Atoms {
    transient: Atom,
    state: Atom,
    modal: Atom,
    fullscreen: Atom,
    pid: Atom,
    protocols: Atom,
    delete: Atom,
}
struct Client {
    connection: RustConnection,
    screen: Screen,
    atoms: Atoms,
    windows: [Window; 4],
    keys: [u64; 4],
    updates: [u64; 4],
    serial: u64,
    xres: bool,
    label: String,
}
impl Client {
    fn new(label: String) -> Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        let screen = connection.setup().roots[screen].clone();
        let atoms = Atoms::load(&connection)?;
        let xres = connection.query_extension(b"X-Resource")?.reply()?.present;
        let mut client = Self {
            connection,
            screen,
            atoms,
            windows: [0; 4],
            keys: [0; 4],
            updates: [0; 4],
            serial: 0,
            xres,
            label,
        };
        for index in 0..4 {
            client.create(index)?;
        }
        client.connection.flush()?;
        client.status()?;
        Ok(client)
    }
    fn run(&mut self) -> Result<()> {
        let mut buffer = Vec::new();
        loop {
            if !self.events()? {
                return Ok(());
            }
            let mut descriptors = [
                libc::pollfd {
                    fd: 0,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.connection.stream().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: The array contains both writable pollfd slots and outlives this blocking poll.
            let ready = unsafe { libc::poll(descriptors.as_mut_ptr(), 2, -1) };
            if ready < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error.into());
            }
            if descriptors[0].revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                let mut chunk = [0u8; 256];
                // SAFETY: The command channel reads stdin into exactly the writable chunk capacity.
                let count = unsafe { libc::read(0, chunk.as_mut_ptr().cast(), chunk.len()) };
                if count == 0 {
                    return Ok(());
                }
                if count < 0 {
                    return Err(io::Error::last_os_error().into());
                }
                buffer.extend_from_slice(&chunk[..count as usize]);
                while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                    if end >= 256 {
                        return Err("X11 command exceeds bound".into());
                    }
                    let line = buffer.drain(..=end).collect::<Vec<_>>();
                    if !self.command(std::str::from_utf8(&line)?)? {
                        return Ok(());
                    }
                }
                if buffer.len() >= 256 {
                    return Err("X11 command exceeds bound".into());
                }
            }
        }
    }
}
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1 || args[0].len() > 80 {
        std::process::exit(2)
    }
    let mut client = match Client::new(args[0].clone()) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if let Err(error) = client.run() {
        // The existing protocol fixture exits cleanly when its owned X server
        // closes, including closure during a pending status/ack roundtrip.
        if error
            .downcast_ref::<x11rb::errors::ConnectionError>()
            .is_some()
            || matches!(
                error.downcast_ref::<x11rb::errors::ReplyError>(),
                Some(x11rb::errors::ReplyError::ConnectionError(_))
            )
        {
            return;
        }
        eprintln!("{error}");
        std::process::exit(2)
    }
}
#[path = "lumen-test-xwayland-relationships/commands.rs"]
mod commands;
#[path = "lumen-test-xwayland-relationships/events.rs"]
mod events;
#[path = "lumen-test-xwayland-relationships/windows.rs"]
mod windows;
