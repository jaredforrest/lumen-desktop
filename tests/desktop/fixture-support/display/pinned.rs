//! Hold an identity across a fixture's stop/resume or failure simulation.
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(crate) struct Process(OwnedFd);

impl Process {
    pub(crate) fn pin(pid: u32) -> io::Result<Self> {
        let pid = libc::pid_t::try_from(pid).map_err(io::Error::other)?;
        if pid <= 1 {
            return Err(io::Error::other("Invalid fixture process"));
        }
        // SAFETY: pidfd_open takes one validated positive PID and zero flags.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: The kernel returns a fresh int descriptor owned only by this wrapper.
        Ok(Self(unsafe { OwnedFd::from_raw_fd(fd as libc::c_int) }))
    }

    pub(crate) fn send(&self, signal: libc::c_int) -> io::Result<()> {
        self.send_scoped(signal, 0)
    }

    pub(crate) fn send_scoped(&self, signal: libc::c_int, flags: libc::c_uint) -> io::Result<()> {
        // SAFETY: The owned pidfd pins one task, even after PID reuse. Null
        // siginfo asks the kernel to supply metadata for the requested Linux signal scope.
        let status = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.0.as_raw_fd(),
                signal,
                std::ptr::null::<libc::siginfo_t>(),
                flags,
            )
        };
        if status < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_retarget_after_reap() -> io::Result<()> {
        assert!(Process::pin(0).is_err());
        assert!(Process::pin(1).is_err());
        let mut child = std::process::Command::new("true").spawn()?;
        let pinned = Process::pin(child.id())?;
        child.wait()?;
        assert_eq!(
            pinned.send(0).unwrap_err().raw_os_error(),
            Some(libc::ESRCH)
        );
        Ok(())
    }
}
