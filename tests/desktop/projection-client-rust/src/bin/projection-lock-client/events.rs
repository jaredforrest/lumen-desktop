use super::*;

pub(super) fn ready(state: &mut State) -> Result<()> {
    if let Some(error) = state.failed.take() {
        return Err(error.into());
    }
    if !state.locked || state.configured < state.outputs.len() {
        return Err("Lock surfaces not configured".into());
    }
    println!("{}", json!({"ready":true,"surfaces":state.outputs.len()}));
    std::io::stdout().flush()?;
    let flags = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_GETFL) };
    if flags < 0
        || unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

pub(super) fn input_ready(connection: &Connection) -> Result<bool> {
    let Some(guard) = connection.prepare_read() else {
        return Ok(false);
    };
    let mut descriptors = [
        libc::pollfd {
            fd: connection.as_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    let polled = unsafe { libc::poll(descriptors.as_mut_ptr(), 2, 100) };
    if polled < 0 {
        drop(guard);
        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            return Ok(false);
        }
        return Err(std::io::Error::last_os_error().into());
    }
    if descriptors[0].revents & libc::POLLIN != 0 {
        guard.read()?;
    } else {
        drop(guard);
    }
    Ok(descriptors[1].revents & (libc::POLLIN | libc::POLLHUP) != 0)
}

pub(super) fn unlock_requested(input: &mut Vec<u8>) -> Result<bool> {
    let mut bytes = [0; 16];
    match std::io::stdin().read(&mut bytes) {
        Ok(0) => return Err("Lock owner input closed".into()),
        Ok(count) => input.extend_from_slice(&bytes[..count]),
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        Err(error) => return Err(error.into()),
    }
    if input.len() > 16 {
        return Err("Lock command bound".into());
    }
    if input.contains(&b'\n') {
        if input.as_slice() != b"u\n" {
            return Err("Unknown lock command".into());
        }
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn serve(
    connection: &Connection,
    queue: &mut wayland_client::EventQueue<State>,
    state: &mut State,
    lock: &ext_session_lock_v1::ExtSessionLockV1,
) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut input = Vec::new();
    loop {
        if Instant::now() > deadline {
            return Err("Lock client lifetime bound".into());
        }
        queue.dispatch_pending(state)?;
        if let Some(error) = state.failed.take() {
            return Err(error.into());
        }
        connection.flush()?;
        if input_ready(connection)? {
            if unlock_requested(&mut input)? {
                lock.unlock_and_destroy();
                queue.roundtrip(state)?;
                return Ok(());
            }
        }
    }
}
