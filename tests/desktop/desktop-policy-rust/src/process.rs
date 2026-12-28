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
        if self.0.try_wait()?.is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, signal);
            }
        }
        let end = Instant::now() + Duration::from_secs(5);
        while self.0.try_wait()?.is_none() {
            if Instant::now() > end {
                unsafe {
                    libc::killpg(self.0.id() as i32, libc::SIGKILL);
                }
                self.0.wait()?;
                break;
            }
            pause(25)
        }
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
