impl Provider {
    pub(super) fn close(&mut self) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        self.child.stdin.take();
        let status = match self.child.wait_timeout(Duration::from_secs(3))? {
            Some(status) => status,
            None => {
                self.terminate()?;
                self.closed = true;
                return Err(error("Provider did not close within deadline"));
            }
        };
        self.child.stdout.take();
        self.closed = true;
        ensure(status.success(), "Provider failed during close")
    }

    fn terminate(&mut self) -> Result<()> {
        if self.child.try_wait()?.is_some() {
            return Ok(());
        }
        let group = libc::pid_t::try_from(self.child.id())?;
        ensure(group > 1, "Invalid provider group")?;
        // SAFETY: start creates a private group via process_group(0). Its
        // leader has not been reaped and this positive ID cannot target our group.
        if unsafe { libc::killpg(group, libc::SIGKILL) } != 0 {
            self.child.kill()?;
        }
        self.child.wait()?;
        Ok(())
    }
}
impl Drop for Provider {
    fn drop(&mut self) {
        if !self.closed {
            self.child.stdin.take();
            let _ = self.terminate();
        }
    }
}
