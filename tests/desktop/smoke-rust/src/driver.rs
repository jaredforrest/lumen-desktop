use super::*;
impl Driver {
    pub(super) fn run_command(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        require(
            output.status.success(),
            format!(
                "{program} {:?} failed: {}",
                args,
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut words = vec![
            "-p",
            self.assets.to_str().ok_or("Non-UTF8 assets")?,
            "ipc",
            "call",
            "desktop",
            method,
        ];
        words.extend_from_slice(args);
        self.run_command("quickshell", &words)
    }
    pub(super) fn ipc_json(&self, method: &str, args: &[&str]) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc(method, args)?)?)
    }
    pub(super) fn state(&self) -> Result<Value> {
        self.ipc_json("filesStatus", &[])
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.keyboard
            .borrow_mut()
            .as_mut()
            .ok_or("Persistent keyboard unavailable")?
            .key(args)
    }
    pub(super) fn capture(&self, name: &str) -> Result<()> {
        self.run_command(
            "grim",
            &[self.run.join(name).to_str().ok_or("Non-UTF8 output")?],
        )?;
        Ok(())
    }
    pub(super) fn launch(&mut self, program: &Path, args: &[&str], name: &str) -> Result<()> {
        self.processes.push(Managed::launch(
            program,
            args,
            &self.vars,
            &self.run.join(format!("{name}.log")),
        )?);
        Ok(())
    }
    pub(super) fn wait_for(
        &self,
        label: &str,
        mut predicate: impl FnMut() -> Result<bool>,
    ) -> Result<()> {
        if let Err(error) = wait(label, || predicate().map(truthy)) {
            self.save_failure();
            let _ = self.capture("failure.png");
            return Err(error);
        }
        Ok(())
    }
}
