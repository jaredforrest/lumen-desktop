//! Scripted physical-key events for a private test compositor.
use std::{
    env,
    fs::File,
    io::{self, Write},
    os::fd::{AsFd, FromRawFd},
    process::{Command, ExitCode},
};
use wayland_client::{
    Connection, QueueHandle, delegate_noop,
    protocol::{wl_registry, wl_seat},
};
mod protocol {
    use wayland_client::{self, protocol::wl_seat};
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::{WL_SEAT_INTERFACE, wl_seat_interface};
        wayland_scanner::generate_interfaces!("protocol.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocol.xml");
}
use protocol::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Manager,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard,
};
#[derive(Default)]
struct State {
    manager: Option<Manager>,
    seat: Option<wl_seat::WlSeat>,
    requested: Option<String>,
    candidates: Vec<wl_seat::WlSeat>,
}
delegate_noop!(State: ignore Manager);
delegate_noop!(State: ignore Keyboard);
impl FixtureEvent<()> for wl_registry::WlRegistry {
    fn apply(
        state: &mut State,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        q: &QueueHandle<State>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_seat" => {
                if state.candidates.len() >= 16 {
                    eprintln!("private seat limit exceeded");
                    std::process::exit(1);
                }
                let seat = registry.bind(name, version.min(7), q, ());
                if state.requested.is_some() {
                    state.candidates.push(seat);
                } else {
                    state.seat = Some(seat);
                }
            }
            "zwp_virtual_keyboard_manager_v1" => {
                state.manager = Some(registry.bind(name, 1, q, ()))
            }
            _ => (),
        }
    }
}
impl FixtureEvent<()> for wl_seat::WlSeat {
    fn apply(
        state: &mut State,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &QueueHandle<State>,
    ) {
        if let wl_seat::Event::Name { name } = event
            && Some(name) == state.requested
        {
            state.seat = Some(seat.clone());
        }
    }
}
fn keymap(keyboard: &Keyboard) -> io::Result<File> {
    let mut cli = Command::new(env!("XKB_CLI"));
    cli.args([
        "compile-keymap",
        "--include",
        env!("XKB_ROOT"),
        "--format",
        "1",
    ]);
    if let Some(file) = env::var_os("LUMEN_TEST_KEYMAP") {
        cli.arg("--from-xkb").arg(file);
    } else {
        cli.arg("--layout")
            .arg(env::var_os("LUMEN_TEST_LAYOUT").unwrap_or_else(|| "us".into()));
    }
    let mut map = cli.output()?;
    if !map.status.success() || map.stdout.is_empty() {
        return Err(io::Error::other("stable keymap unavailable"));
    }
    map.stdout.push(0);
    // SAFETY: a static NUL-terminated label and a fresh descriptor owned by File.
    let fd =
        unsafe { libc::memfd_create(c"private-physical-keyboard".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: Successful memfd_create transfers the fresh keymap descriptor exactly once into File.
    let mut file = unsafe { File::from_raw_fd(fd) };
    file.write_all(&map.stdout)?;
    keyboard.keymap(1, file.as_fd(), map.stdout.len() as u32);
    Ok(file)
}
mod commands;
fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue();
    let q = queue.handle();
    let mut state = State {
        requested: env::var("LUMEN_TEST_SEAT").ok(),
        ..State::default()
    };
    let _registry = conn.display().get_registry(&q, ());
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    let manager = state
        .manager
        .as_ref()
        .ok_or("private virtual keyboard unavailable")?;
    let seat = state.seat.as_ref().ok_or("private seat unavailable")?;
    let keyboard = manager.create_virtual_keyboard(seat, &q, ());
    let map = keymap(&keyboard)?;
    queue.roundtrip(&mut state)?;
    drop(map);
    println!("ready");
    let code = commands::input(&keyboard, || queue.roundtrip(&mut state).is_ok());
    keyboard.modifiers(0, 0, 0, 0);
    keyboard.destroy();
    let _ = queue.roundtrip(&mut state);
    Ok(code)
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => code.into(),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

type ClientState = State;
#[path = "../../wayland-fixtures/src/dispatch.rs"]
mod event_dispatch;
use event_dispatch::FixtureEvent;
