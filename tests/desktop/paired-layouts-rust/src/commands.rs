use super::*;

impl Fixture<'_> {
    pub(super) fn launch_foot(&mut self, name: &str) -> Result<()> {
        self.children.launch(
            &self.foot,
            &[
                "-o",
                "resize-by-cells=no",
                &format!("--app-id={name}"),
                "sleep",
                "180",
            ],
            &self.values,
            &self.options.output.join(format!("{name}.log")),
            false,
        )?;
        wait(&format!("{name} window"), || self.app(name))?;
        Ok(())
    }
    pub(super) fn launch_client(&mut self, mode: &str, log: &str) -> Result<usize> {
        let index = self.children.launch(
            &self.options.constraint,
            &[mode],
            &self.values,
            &self.options.output.join(log),
            true,
        )?;
        wait("constraint client", || self.app("constraint-test"))?;
        Ok(index)
    }
    pub(super) fn client(&mut self, index: usize, command: &str) -> Result<()> {
        self.children.send(index, command)
    }
    pub(super) fn close_client(&mut self, index: usize) -> Result<()> {
        self.client(index, "q")?;
        self.children.wait_exit(index)
    }
    pub(super) fn query(&self, kind: &str) -> Result<Value> {
        Ok(serde_json::from_str(&call(
            &self.swaymsg,
            &["-r", "-t", kind],
            &self.values,
        )?)?)
    }
    pub(super) fn ipc(&self, command: &str, success: bool) -> Result<Value> {
        let output = Command::new("timeout")
            .arg("5s")
            .arg(&self.swaymsg)
            .args(["-r", command])
            .env_clear()
            .envs(&self.values)
            .output()?;
        let answer: Value = serde_json::from_slice(&output.stdout)?;
        require(
            answer
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == success)),
            format!("Sway command {command} returned {answer}"),
        )?;
        thread::sleep(Duration::from_millis(120));
        Ok(answer)
    }
    pub(super) fn yes(&self, command: &str) -> Result<()> {
        self.ipc(command, true)?;
        Ok(())
    }
    pub(super) fn no(&self, command: &str) -> Result<()> {
        self.ipc(command, false)?;
        Ok(())
    }
    pub(super) fn unavailable(&self, command: &str) -> Result<Value> {
        self.rejected(
            command,
            "paired-minimize-command.json",
            "Window action is unavailable",
        )
    }
    pub(super) fn rejected(
        &self,
        command: &str,
        receipt_name: &str,
        expected_error: &str,
    ) -> Result<Value> {
        let output = Command::new("timeout")
            .arg("5s")
            .arg(&self.swaymsg)
            .args(["-r", command])
            .env_clear()
            .envs(&self.values)
            .output()?;
        let receipt = json!({"command":command,"exitCode":output.status.code(),
            "stdout":String::from_utf8_lossy(&output.stdout),"stderr":String::from_utf8_lossy(&output.stderr)});
        fs::write(
            self.options.output.join(receipt_name),
            serde_json::to_vec_pretty(&receipt)?,
        )?;
        unavailable_reply(output.status.code(), &output.stdout, expected_error)?;
        Ok(receipt)
    }
}
