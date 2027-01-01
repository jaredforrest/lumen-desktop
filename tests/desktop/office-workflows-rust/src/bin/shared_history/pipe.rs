fn nonblocking(fd: i32) -> Result<()> {
    // SAFETY: fd borrows the open child stdin. F_GETFL takes no extra argument.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    // SAFETY: F_SETFL takes an integer, preserving all existing status flags.
    let enabled = flags >= 0 && unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } >= 0;
    ensure(enabled, "Nonblocking provider input unavailable")
}

fn wait_fd(fd: i32, events: i16, deadline: Instant) -> Result<()> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    ensure(!remaining.is_zero(), "Bounded provider response deadline")?;
    let mut poll = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // SAFETY: poll borrows a single initialized pollfd for the bounded wait.
    let result = unsafe {
        libc::poll(
            &mut poll,
            1,
            remaining.as_millis().min(i32::MAX as u128) as i32,
        )
    };
    ensure(result > 0, "Bounded provider pipe deadline")?;
    Ok(())
}
