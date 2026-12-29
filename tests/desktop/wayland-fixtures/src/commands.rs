use super::*;
use rustix::event::{PollFd, PollFlags, poll};
impl State {
    fn dialog_cmd(&mut self, q: &Handle, command: &str) -> Result<()> {
        match command {
            "modal" => {
                if self.dialog.is_none() {
                    self.dialog = Some(
                        self.dialogs
                            .as_ref()
                            .ok_or("missing dialogs")?
                            .get_xdg_dialog(&self.window(2)?.top, q, ()),
                    );
                }
                self.dialog.as_ref().ok_or("missing dialog")?.set_modal();
            }
            "unmodal" => self.dialog.as_ref().ok_or("missing dialog")?.unset_modal(),
            "unparent" => self.window(2)?.top.set_parent(None),
            "reparent" => self.window(2)?.top.set_parent(Some(&self.window(1)?.top)),
            "destroy-dialog" => self.dialog.take().ok_or("missing dialog")?.destroy(),
            _ => return Err("unknown dialog action".into()),
        }
        Ok(())
    }
    fn relationship_cmd(&mut self, q: &Handle, command: &str) -> Result<()> {
        match command {
            "modal" | "unmodal" | "unparent" | "reparent" | "destroy-dialog" => {
                self.dialog_cmd(q, command)?
            }
            "close-parent" => self.close(0),
            "close-second" => self.close(1),
            "close-panel" => self.close(2),
            "reopen-second" => self.relationship_window(q, 1)?,
            "reopen-panel" => self.relationship_window(q, 2)?,
            _ => {
                eprintln!("unknown command");
                std::process::exit(8);
            }
        }
        Ok(())
    }
    fn constraint_cmd(&mut self, q: &Handle, c: u8) -> Result<()> {
        match c {
            b'l' | b'c' | b'u' => self.pointer_cmd(q, c)?,
            b't' | b'f' => self.transient(q, c == b't')?,
            b'd' if self.windows[1].is_some() => {
                self.close(1);
                println!("dialog-closed");
            }
            b'n' if self.windows[1].is_some() => {
                let row = self.window(1)?;
                row.top.set_parent(None);
                row.surface.commit();
                println!("dialog-independent");
            }
            b'p' if self.windows[0].is_some() => {
                self.close(0);
                println!("parent-closed");
            }
            _ => (),
        }
        Ok(())
    }
}
fn input_ready(conn: &Connection, queue: &Queue) -> Result<bool> {
    let Some(guard) = queue.prepare_read() else {
        return Ok(false);
    };
    let stdin = io::stdin();
    let mut fds = [
        PollFd::new(conn, PollFlags::IN),
        PollFd::new(&stdin, PollFlags::IN),
    ];
    match poll(&mut fds, None) {
        Err(rustix::io::Errno::INTR) => return Ok(false),
        Err(e) => return Err(e.into()),
        Ok(_) => (),
    }
    if fds[0].revents().intersects(PollFlags::ERR | PollFlags::HUP) {
        return Err("compositor disconnected".into());
    }
    if fds[0].revents().contains(PollFlags::IN) {
        guard.read()?;
    }
    Ok(fds[1].revents().intersects(PollFlags::IN | PollFlags::HUP))
}
pub(super) fn serve(conn: &Connection, queue: &mut Queue, state: &mut State) -> Result<()> {
    let mut line = Vec::new();
    loop {
        queue.dispatch_pending(state)?;
        io::stdout().flush()?;
        conn.flush()?;
        if !input_ready(conn, queue)? {
            continue;
        }
        queue.dispatch_pending(state)?;
        let mut byte = [0];
        if rustix::io::read(io::stdin(), &mut byte[..])? == 0 {
            return Ok(());
        }
        if !command_byte(state, queue, &mut line, byte[0])? {
            return Ok(());
        }
    }
}
fn command_byte(
    state: &mut State,
    queue: &mut Queue,
    line: &mut Vec<u8>,
    byte: u8,
) -> Result<bool> {
    let q = queue.handle();
    if !state.relationships {
        if byte == b'q' {
            return Ok(false);
        }
        state.constraint_cmd(&q, byte)?;
        return Ok(true);
    }
    if byte != b'\n' {
        if line.len() == 79 {
            return Err("command too long".into());
        }
        line.push(byte);
        return Ok(true);
    }
    let command = std::str::from_utf8(line)?;
    if command == "quit" {
        return Ok(false);
    }
    state.relationship_cmd(&q, command)?;
    queue.roundtrip(state)?;
    println!("ack {command}");
    line.clear();
    Ok(true)
}
