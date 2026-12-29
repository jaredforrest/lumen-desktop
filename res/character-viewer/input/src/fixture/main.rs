//! Test input method for the private nested search composition fixture.
mod events;
#[path = "../protocol.rs"]
pub mod protocol;
use protocol::{
    zwp_input_method_keyboard_grab_v2 as grab,
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2 as Manager, zwp_input_method_v2 as method,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    error::Error,
    io::{self, Write},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    protocol::{wl_keyboard, wl_registry, wl_seat},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Queue = wayland_client::EventQueue<State>;
type Handle = QueueHandle<State>;
#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<Manager>,
    method: Option<method::ZwpInputMethodV2>,
    grab: Option<grab::ZwpInputMethodKeyboardGrabV2>,
    serial: u32,
    active: bool,
    pending: bool,
    unavailable: bool,
    composing: bool,
}
fn command(line: &str) -> Result<(u32, char)> {
    let mut tokens = line.split_whitespace();
    let id = tokens.next().ok_or("missing id")?.parse::<u32>()?;
    let op = tokens.next().ok_or("missing operation")?.parse::<char>()?;
    if id == 0 || tokens.next().is_some() || !matches!(op, 'p' | 'g' | 'c' | 'x' | 'r' | 's') {
        return Err("invalid input-method command".into());
    }
    Ok((id, op))
}
impl State {
    fn apply(&mut self, q: &Handle, op: char) -> Result<()> {
        let method = self.method.as_ref().ok_or("no input method")?;
        match op {
            'p' | 'g' => {
                if !self.active {
                    return Err("no active editor".into());
                }
                if op == 'g' && self.grab.is_none() {
                    self.grab = Some(method.grab_keyboard(q, ()));
                }
                self.composing = true;
                method.set_preedit_string("にほん".into(), 9, 9);
                method.commit(self.serial);
            }
            'c' | 'x' => {
                method.set_preedit_string(String::new(), 0, 0);
                if op == 'c' {
                    method.commit_string("café é 😀 日本語".into());
                }
                method.commit(self.serial);
                self.composing = false;
            }
            'r' => {
                if let Some(grab) = self.grab.take() {
                    grab.release();
                }
            }
            's' => (),
            _ => return Err("unsupported operation".into()),
        }
        Ok(())
    }
}
fn ready(conn: &Connection, queue: &Queue) -> Result<bool> {
    let Some(guard) = queue.prepare_read() else {
        return Ok(false);
    };
    let input = io::stdin();
    let mut fds = [
        PollFd::new(conn, PollFlags::IN),
        PollFd::new(&input, PollFlags::IN),
    ];
    if poll(
        &mut fds,
        Some(&Timespec {
            tv_sec: 15,
            tv_nsec: 0,
        }),
    )? == 0
    {
        return Err("command timeout".into());
    }
    if fds[0].revents().intersects(PollFlags::HUP | PollFlags::ERR) {
        return Err("lost compositor".into());
    }
    if fds[0].revents().contains(PollFlags::IN) {
        guard.read()?;
    }
    Ok(fds[1].revents().intersects(PollFlags::IN | PollFlags::HUP))
}
fn serve(conn: &Connection, queue: &mut Queue, state: &mut State) -> Result<()> {
    let mut buffer = [0; 1024];
    let mut count = 0;
    loop {
        queue.dispatch_pending(state)?;
        conn.flush()?;
        io::stdout().flush()?;
        if !ready(conn, queue)? {
            continue;
        }
        queue.dispatch_pending(state)?;
        if rustix::io::read(io::stdin(), &mut buffer[count..count + 1])? == 0 {
            return Ok(());
        }
        count += 1;
        if buffer[count - 1] == b'\n' {
            let (id, op) = command(std::str::from_utf8(&buffer[..count])?)?;
            state.apply(&queue.handle(), op)?;
            queue.roundtrip(state)?;
            println!("ack {id} {}", u8::from(state.active));
            count = 0;
        } else if count == buffer.len() {
            return Err("command too long".into());
        }
    }
}
fn main() -> Result<()> {
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue();
    let mut state = State::default();
    let q = queue.handle();
    conn.display().get_registry(&q, ());
    queue.roundtrip(&mut state)?;
    let seat = state.seat.as_ref().ok_or("missing seat")?;
    let manager = state.manager.take().ok_or("missing manager")?;
    state.method = Some(manager.get_input_method(seat, &q, ()));
    queue.roundtrip(&mut state)?;
    if state.unavailable {
        return Err("input method unavailable".into());
    }
    println!("ready");
    serve(&conn, &mut queue, &mut state)?;
    if let Some(grab) = state.grab {
        grab.release();
    }
    if let Some(method) = state.method.take() {
        method.destroy();
    }
    manager.destroy();
    state.grab = None;
    queue.roundtrip(&mut state)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_are_numbered_and_bounded() {
        for op in ['p', 'g', 'c', 'r', 'x', 's'] {
            assert_eq!(command(&format!("35 {op}\n")).ok(), Some((35, op)));
        }
        for bad in ["", "0 c", "1 p g", "1 z", "2", "x c", "12 go"] {
            assert!(command(bad).is_err());
        }
    }
}
