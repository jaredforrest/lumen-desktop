use super::*;

fn input_ready(connection: &Connection, queue: &wayland_client::EventQueue<State>) -> Result<bool> {
    let Some(guard) = queue.prepare_read() else {
        return Ok(false);
    };
    let mut fds = [
        libc::pollfd {
            fd: connection.as_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    let result = unsafe { libc::poll(fds.as_mut_ptr(), 2, 1000) };
    if result < 0 {
        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            drop(guard);
            return Ok(false);
        }
        return Err(std::io::Error::last_os_error().into());
    }
    if fds[0].revents & libc::POLLIN != 0 {
        guard.read()?;
    } else {
        drop(guard);
    }
    Ok(fds[1].revents & (libc::POLLIN | libc::POLLHUP) != 0)
}

fn keep_running(
    queue: &mut wayland_client::EventQueue<State>,
    state: &mut State,
    qh: &QueueHandle<State>,
    input: &mut Vec<u8>,
) -> Result<bool> {
    let mut bytes = [0_u8; 128];
    let count = match std::io::stdin().read(&mut bytes) {
        Ok(0) => return Ok(false),
        Ok(count) => count,
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(true),
        Err(error) => return Err(error.into()),
    };
    input.extend_from_slice(&bytes[..count]);
    if input.len() > 256 {
        return Err("Protocol command input exceeded bound".into());
    }
    while let Some(end) = input.iter().position(|b| *b == b'\n') {
        let line = input.drain(..=end).collect::<Vec<_>>();
        let command = std::str::from_utf8(&line[..end])?;
        if command.len() > 80 {
            return Err("Protocol command exceeded bound".into());
        }
        if !state.command(qh, command)? {
            return Ok(false);
        }
        queue.roundtrip(state)?;
        queue.roundtrip(state)?;
        println!(
            "{}",
            json!({"ack":command,"fullscreen":state.fullscreen,"configures":state.configures})
        );
        std::io::stdout().flush()?;
    }
    Ok(true)
}

pub(super) fn serve(
    connection: &Connection,
    queue: &mut wayland_client::EventQueue<State>,
    state: &mut State,
    qh: &QueueHandle<State>,
) -> Result<()> {
    let flags = unsafe { libc::fcntl(0, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(0, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut input = Vec::new();
    loop {
        if Instant::now() >= deadline {
            return Err("Disposable protocol client lifetime exceeded".into());
        }
        queue.dispatch_pending(state)?;
        connection.flush()?;
        if let Some(error) = state.error.take() {
            return Err(error.into());
        }
        if input_ready(connection, queue)? {
            if !keep_running(queue, state, qh, &mut input)? {
                return Ok(());
            }
        }
    }
}
