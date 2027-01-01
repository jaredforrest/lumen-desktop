use super::*;
pub(super) fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    require(output.status.success(), "Launcher environment failed")?;
    copy_assets::parse_environment(&output.stdout)
}
impl Children {
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let stream = File::options().append(true).create(true).open(log)?;
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(envs).process_group(0);
        let input = if interactive {
            Stdio::piped()
        } else {
            Stdio::null()
        };
        command
            .stdin(input)
            .stdout(stream.try_clone()?)
            .stderr(stream);
        let child = command.spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
    pub(super) fn stop(&mut self, index: usize, seconds: u64) -> Result<()> {
        if self.0[index].try_wait()?.is_none() {
            unsafe { libc::killpg(self.0[index].id() as i32, libc::SIGTERM) };
        }
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if self.0[index].try_wait()?.is_some() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(fail("Child did not stop"));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe { libc::killpg(child.id() as i32, libc::SIGTERM) };
            }
        }
        for child in self.0.iter_mut().rev() {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                if Instant::now() >= deadline {
                    unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
pub(super) fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Private Trash acceptance timed out ({label}): {last}"
            )));
        }
        thread::sleep(Duration::from_millis(80));
    }
}
