use super::*;

impl Harness {
    pub(super) fn lock(&mut self, lock_client: &Option<PathBuf>) -> Result<u32> {
        let lock = lock_client.as_ref().ok_or("Lock peer required")?;
        let log = File::create(self.opt.output.join("command-lock-peer.log"))?;
        let mut process = Command::new(lock);
        process
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        unsafe {
            process.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let child = process.spawn()?;
        let lock_pid = child.id();
        self.processes.push(ChildProcess(child));
        wait("actual native locked authority", || {
            let value: Value = serde_json::from_str(&self.call(&[
                "swaymsg".into(),
                "-r".into(),
                "-t".into(),
                "get_version".into(),
            ])?)?;
            Ok((value["lumen_session_lock"]["locked"] == true).then_some(()))
        })?;
        Ok(lock_pid)
    }
}

impl Harness {
    pub(super) fn deny_locked(&mut self, command: &Path, checks: &mut Vec<String>) -> Result<()> {
        for action in ["read-all", "where-am-i"] {
            let (code, result) = self.reader_command(command, action, None)?;
            ensure(
                code == 1 && result["reason"] == "session_unavailable",
                "Locked compositor disclosed reader content",
            )?;
        }
        let (code, result) = self.reader_command(command, "stop", None)?;
        ensure(
            code == 0 && result["accepted"] == true,
            "Locked stop failed",
        )?;
        checks.push(
            "actual locked compositor denies reader content commands while allowing safe stop"
                .into(),
        );
        Ok(())
    }
}

impl Harness {
    pub(super) fn unlock(&mut self, lock_pid: u32) -> Result<()> {
        let peer = self
            .processes
            .iter_mut()
            .find(|p| p.0.id() == lock_pid)
            .ok_or("Lock peer missing")?;
        peer.0
            .stdin
            .as_mut()
            .ok_or("Lock peer stdin")?
            .write_all(b"u\n")?;
        wait("actual native unlock", || {
            let value: Value = serde_json::from_str(&self.call(&[
                "swaymsg".into(),
                "-r".into(),
                "-t".into(),
                "get_version".into(),
            ])?)?;
            Ok((value["lumen_session_lock"]["locked"] == false).then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn deny_disconnected(
        &mut self,
        command: &Path,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        let mut missing = self.env.clone();
        missing.insert(
            "SWAYSOCK".into(),
            self.runtime
                .join("missing-compositor.sock")
                .display()
                .to_string(),
        );
        let (code, result) = self.reader_command(command, "where-am-i", Some(&missing))?;
        ensure(
            code == 1 && result["reason"] == "session_unavailable",
            "Disconnected compositor disclosed reader content",
        )?;
        let (code, result) = self.reader_command(command, "stop", Some(&missing))?;
        ensure(
            code == 0 && result["accepted"] == true,
            "Disconnected stop failed",
        )?;
        checks.push(
            "disconnected compositor fails closed for reading but preserves safe owned stop".into(),
        );
        Ok(())
    }
}

impl Harness {
    pub(super) fn test_lock(
        &mut self,
        reader_command: &Option<PathBuf>,
        lock_client: &Option<PathBuf>,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        if let Some(command) = reader_command {
            let lock_pid = self.lock(lock_client)?;
            self.deny_locked(command, checks)?;
            self.unlock(lock_pid)?;
            self.deny_disconnected(command, checks)?;
        }
        Ok(())
    }
}
