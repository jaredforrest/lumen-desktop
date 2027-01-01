use super::*;

#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;
impl Drop for Managed {
    fn drop(&mut self) {
        child_group::stop(&mut self.0, Duration::from_secs(3));
    }
}
impl Managed {
    pub(super) fn launch_stdin(
        program: &Path,
        args: &[&str],
        vars: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        let file = File::create(log)?;
        Ok(Self(
            Command::new(program)
                .args(args)
                .env_clear()
                .envs(vars)
                .stdin(Stdio::piped())
                .stdout(Stdio::from(file.try_clone()?))
                .stderr(Stdio::from(file))
                .process_group(0)
                .spawn()?,
        ))
    }
    pub(super) fn send(&mut self, line: &str) -> Result<()> {
        self.0
            .stdin
            .as_mut()
            .ok_or("Pointer stdin unavailable")?
            .write_all(line.as_bytes())?;
        Ok(())
    }
    pub(super) fn stop(&mut self) -> Result<()> {
        if self.0.try_wait()?.is_none() {
            child_group::stop(&mut self.0, Duration::from_secs(5));
            if self.0.try_wait()?.is_none() {
                return Err(fail("Search history fixture did not exit"));
            }
        }
        Ok(())
    }
}
