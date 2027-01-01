use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(super) struct Target {
    pub(super) pid: u32,
    handle: OwnedFd,
}

impl Target {
    pub(super) fn open(pid: u32) -> io::Result<Self> {
        if pid <= 1 || pid > i32::MAX as u32 {
            return Err(io::Error::other("Invalid shell PID"));
        }
        // SAFETY: pidfd_open accepts a positive Linux PID and zero flags, with no pointer arguments.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as i32, 0u32) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: successful pidfd_open transferred one new descriptor to this process.
        let handle = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        Ok(Self { pid, handle })
    }

    pub(super) fn stop(&self) -> io::Result<()> {
        // SAFETY: the borrowed pidfd pins the original target. Null requests kernel-generated signal data.
        let rc = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.handle.as_raw_fd(),
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            )
        };
        if rc < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error);
            }
        }
        Ok(())
    }
}

#[test]
fn rejects_group_and_reserved_targets() {
    for pid in [0, 1, u32::MAX] {
        assert!(Target::open(pid).is_err());
    }
}

#[test]
fn cleanup_is_bound_to_one_child() -> io::Result<()> {
    use std::os::unix::process::ExitStatusExt;
    let mut child = std::process::Command::new("sleep").arg("5").spawn()?;
    let target = Target::open(child.id())?;
    target.stop()?;
    assert_eq!(child.wait()?.signal(), Some(libc::SIGKILL));
    target.stop()
}
