use super::*;

pub(super) struct OwnedPause(std::os::fd::OwnedFd);
impl OwnedPause {
    pub(super) fn new(f: &mut Fixture, process: usize) -> Result<Self> {
        use std::os::fd::FromRawFd;
        require(
            f.processes[process].0.try_wait()?.is_none(),
            "Owned configure participant exited",
        )?;
        let pid = f.processes[process].0.id();
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        require(fd >= 0, "Owned configure participant pidfd unavailable")?;
        let guard = Self(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd as i32) });
        guard.signal(libc::SIGSTOP)?;
        wait_true("owned configure participant stopped", || {
            Ok(fs::read_to_string(format!("/proc/{pid}/status"))?
                .lines()
                .any(|line| line.starts_with("State:") && line.contains("T (stopped)")))
        })?;
        Ok(guard)
    }
    pub(super) fn signal(&self, signal: i32) -> Result<()> {
        use std::os::fd::AsRawFd;
        require(
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    self.0.as_raw_fd(),
                    signal,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                )
            } == 0,
            "Owned participant signal failed",
        )
    }
}
impl Drop for OwnedPause {
    fn drop(&mut self) {
        let _ = self.signal(libc::SIGCONT);
    }
}
