use super::*;
pub(super) struct Private(pub(super) PathBuf);
impl Private {
    pub(super) fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = PathBuf::from(format!(
            "/tmp/ldp-{}-{}",
            std::process::id(),
            stamp % 1_000_000_000
        ));
        fs::create_dir(&root)?;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
        Ok(Self(root))
    }
}
pub(super) struct ChildProcess(pub(super) Child);
impl ChildProcess {
    pub(super) fn stop(&mut self, signal: i32) -> Result<()> {
        crate::checked_group::stop(&mut self.0, signal, Duration::from_secs(5))?;
        Ok(())
    }
}
impl Drop for Private {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Drop for ChildProcess {
    fn drop(&mut self) {
        let _ = self.stop(libc::SIGTERM);
    }
}


pub(super) fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: Signal zero probes one positive process ID without signalling.
    pid > 1 && unsafe { libc::kill(pid, 0) == 0 }
}
