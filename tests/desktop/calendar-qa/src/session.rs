use super::*;
impl Session {
    pub(super) fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env_remove("AT_SPI_BUS_ADDRESS")
            .env_remove("DISPLAY");
        command.envs(self.env.iter().cloned());
        command
    }

    pub(super) fn launch(
        &mut self,
        program: impl AsRef<OsStr>,
        args: &[&str],
        name: &str,
    ) -> Result<()> {
        let log = File::create(self.output.join(format!("{name}.log")))?;
        let child = self
            .command(program)
            .args(args)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .process_group(0)
            .spawn()?;
        self.children.push(child);
        Ok(())
    }

    pub(super) fn stop_last(&mut self) -> Result<()> {
        let mut child = self.children.pop().ok_or("No child to stop")?;
        unsafe {
            libc::kill(-(child.id() as i32), libc::SIGTERM);
        }
        let start = Instant::now();
        while child.try_wait()?.is_none() && start.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(50));
        }
        if child.try_wait()?.is_none() {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
        }
        let _ = child.wait();
        Ok(())
    }

    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let mut child = self
            .command(program)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let start = Instant::now();
        loop {
            if child.try_wait()?.is_some() {
                break;
            }
            if start.elapsed() > Duration::from_secs(12) {
                child.kill()?;
                return Err(format!("{program} timed out").into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(format!(
                "{program} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        Ok(String::from_utf8(output.stdout)?)
    }

    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut all = vec![
            "-p",
            self.ui.to_str().unwrap(),
            "ipc",
            "call",
            if matches!(self.mode, Mode::Popover) {
                "audit"
            } else {
                "calendarTest"
            },
            method,
        ];
        all.extend_from_slice(args);
        self.call("quickshell", &all)
    }

    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(self.ipc("status", &[])?.trim())?)
    }

    pub(super) fn wait(&self, label: &str, mut predicate: impl FnMut() -> bool) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(25) {
            if predicate() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(150));
        }
        Err(format!("{label} timed out; inspect {}", self.output.display()).into())
    }

    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        self.call(
            "grim",
            &[self.output.join(format!("{name}.png")).to_str().unwrap()],
        )?;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGTERM);
                }
                for _ in 0..50 {
                    if child.try_wait().ok().flatten().is_some() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                if child.try_wait().ok().flatten().is_none() {
                    unsafe {
                        libc::kill(-(child.id() as i32), libc::SIGKILL);
                    }
                }
            }
            let _ = child.wait();
        }
    }
}
