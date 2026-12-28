use super::*;

impl Fixture {
    pub(super) fn launch(&mut self, args: &[&str], name: &str) -> Result<usize> {
        let log = File::create(self.out.join(format!("{name}.log")))?;
        let mut command = Command::new(args[0]);
        command
            .args(&args[1..])
            .env_clear()
            .envs(&self.env)
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        let child = command.spawn()?;
        self.children.push(child);
        Ok(self.children.len() - 1)
    }
    pub(super) fn call(&self, args: &[&str]) -> Result<String> {
        let result = Command::new("timeout")
            .arg("12s")
            .args(args)
            .env_clear()
            .envs(&self.env)
            .output()?;
        require(
            result.status.success(),
            format!(
                "Command {args:?} failed: {}",
                String::from_utf8_lossy(&result.stderr)
            ),
        )?;
        Ok(String::from_utf8(result.stdout)?.trim().to_owned())
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        self.call(&["grim", &path(&self.out.join(name))])?;
        Ok(())
    }
    pub(super) fn socket(&self, prefix: &str) -> Result<PathBuf> {
        Ok(fs::read_dir(&self.runtime)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .find(|entry| {
                entry
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
            })
            .ok_or_else(|| fail(format!("Missing {prefix} socket")))?)
    }
    pub(super) fn ipc(&self, qml: &Path, target: &str, method: &str) -> Result<String> {
        self.call(&[
            "quickshell",
            "-p",
            &path(qml),
            "ipc",
            "call",
            target,
            method,
        ])
    }
    pub(super) fn stop(&mut self, index: usize) -> Result<()> {
        let child = &mut self.children[index];
        if child.try_wait()?.is_none() {
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGTERM);
            }
            for _ in 0..30 {
                if child.try_wait()?.is_some() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(100));
            }
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            child.wait()?;
        }
        Ok(())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGTERM);
                }
                if child.try_wait().ok().flatten().is_none() {
                    let _ = child.kill();
                }
            }
            let _ = child.wait();
        }
    }
}
