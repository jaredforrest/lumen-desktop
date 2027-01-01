//! Fallible teardown for owned fixtures created with process_group(0).
use std::{
    io,
    process::Child,
    thread,
    time::{Duration, Instant},
};

fn send(group: i32, signal: i32) -> io::Result<()> {
    // SAFETY: stop only passes a positive, non-special process group ID
    // while still owning its unreaped leader.
    if unsafe { libc::killpg(group, signal) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn stop(child: &mut Child, signal: i32, grace: Duration) -> io::Result<()> {
    let group = i32::try_from(child.id()).map_err(io::Error::other)?;
    if group <= 1 {
        return Err(io::Error::other("invalid fixture process group"));
    }
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    send(group, signal)?;
    let deadline = Instant::now() + grace;
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            send(group, libc::SIGKILL)?;
            child.wait()?;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}
