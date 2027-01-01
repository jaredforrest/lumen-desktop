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
        crate::new_session::configure(&mut command);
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
        checked_group::stop(&mut self.children[index], libc::SIGTERM, Duration::from_secs(3))?;
        Ok(())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = checked_group::stop(child, libc::SIGTERM, Duration::from_secs(3));
        }
    }
}
