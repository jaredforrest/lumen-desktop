//! Simulate a disconnect only for workers owned by the disposable server.
use super::*;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

fn descendants(pid: u32) -> Result<Vec<u32>> {
    let mut result = vec![];
    for child in fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))?.split_whitespace()
    {
        let child = child.parse()?;
        result.extend(descendants(child)?);
        result.push(child);
    }
    Ok(result)
}

fn pin(pid: u32) -> Result<OwnedFd> {
    let pid = libc::pid_t::try_from(pid)?;
    ensure(pid > 1, "Invalid fixture worker")?;
    // SAFETY: Linux pidfd_open takes a positive PID and zero flags, without pointers.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: pidfd_open returned a new descriptor and ownership transfers once.
    Ok(unsafe { OwnedFd::from_raw_fd(fd.try_into()?) })
}

pub(super) fn interrupt(server: &mut std::process::Child) -> Result<()> {
    ensure(server.try_wait()?.is_none(), "Fixture server exited")?;
    let mut pinned = Vec::new();
    for worker in descendants(server.id())? {
        pinned.push((worker, pin(worker)?));
    }
    ensure(!pinned.is_empty(), "No owned SSH connection workers")?;
    let owned = descendants(server.id())?;
    ensure(server.try_wait()?.is_none(), "Fixture server exited")?;
    for (worker, fd) in pinned {
        ensure(owned.contains(&worker), "Fixture worker changed parent")?;
        // SAFETY: fd pins the rechecked descendant across PID reuse. Null siginfo
        // and zero flags request standard kernel-generated signal metadata.
        let result = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                fd.as_raw_fd(),
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            )
        };
        if result < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error.into());
            }
        }
    }
    Ok(())
}
