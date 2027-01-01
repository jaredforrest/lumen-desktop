use super::*;

impl Children {
    pub(super) fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let file = File::create(log)?;
        let input = if interactive {
            Stdio::piped()
        } else {
            Stdio::null()
        };
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(values)
            .stdin(input)
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
    pub(super) fn send(&mut self, index: usize, command: &str) -> Result<()> {
        // Deliver the entire line before the client can exit on the quit byte.
        self.send_burst(index, &format!("{command}\n"))
    }
    pub(super) fn send_burst(&mut self, index: usize, commands: &str) -> Result<()> {
        let input = self.0[index]
            .stdin
            .as_mut()
            .ok_or("Interactive child input unavailable")?;
        input.write_all(commands.as_bytes())?;
        input.flush()?;
        Ok(())
    }
    pub(super) fn wait_exit(&mut self, index: usize) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(status) = self.0[index].try_wait()? {
                return require(status.success(), format!("Client {index} exited {status}"));
            }
            require(
                Instant::now() < deadline,
                format!("Client {index} did not exit"),
            )?;
            thread::sleep(Duration::from_millis(25));
        }
    }
}
// Do not target a stale process group after losing ownership of the child.
fn needs_cleanup(child: &mut Child) -> bool {
    matches!(child.try_wait(), Ok(None))
}

impl Drop for Children {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if needs_cleanup(child) {
                // SAFETY: launch created a fresh process group with its leader's PID.
                // This owner has not reaped it, so its group ID cannot be reused.
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGTERM);
                }
            }
        }
        for child in self.0.iter_mut().rev() {
            let deadline = Instant::now() + Duration::from_secs(3);
            while needs_cleanup(child) {
                if Instant::now() >= deadline {
                    // SAFETY: the grace period expired with the same group leader still unreaped.
                    unsafe {
                        libc::killpg(child.id() as i32, libc::SIGKILL);
                    }
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
