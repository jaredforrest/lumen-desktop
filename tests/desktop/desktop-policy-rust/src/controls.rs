use super::*;
impl Context {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let target = scenarios::lookup(&self.opt.scenario)?.target;
        let qml = path(&self.qml);
        let mut all = vec!["-p", qml.as_str(), "ipc", "call", target, method];
        all.extend_from_slice(args);
        self.call("quickshell", &all)
    }
    pub(super) fn ui(&self) -> Result<Value> {
        let state: Value = serde_json::from_str(&self.ipc("status", &[])?)?;
        save(&self.opt.output.join("last-ui.json"), &state)?;
        Ok(state)
    }
    pub(super) fn picture(&self, name: &str) -> Result<()> {
        self.call(
            option_env!("LUMEN_GRIM").unwrap_or("grim"),
            &[&path(&self.opt.output.join(name))],
        )?;
        Ok(())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn write(&mut self, index: usize, text: &str) -> Result<()> {
        let stdin = self.children[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Process stdin unavailable")?;
        stdin.write_all(text.as_bytes())?;
        stdin.flush()?;
        Ok(())
    }
    pub(super) fn pointer_start(&mut self) -> Result<()> {
        let tool = path(self.opt.pointer.as_ref().ok_or("Missing pointer tool")?);
        self.pointer =
            Some(self.launch(&tool, &["pointer", "move", "0", "0"], "pointer.log", true)?);
        Ok(())
    }
    pub(super) fn pointer_command(&mut self, command: &str) -> Result<()> {
        self.write(
            self.pointer.ok_or("Pointer not started")?,
            &format!("{command}\n"),
        )?;
        pause(70);
        Ok(())
    }
    pub(super) fn move_pointer(&mut self, point: (f64, f64)) -> Result<()> {
        if self.held {
            self.pointer_command(&format!(
                "m {} {}",
                point.0 - self.position.0,
                point.1 - self.position.1
            ))?
        } else {
            self.checked(&format!(
                "seat seat0 cursor set {} {}",
                point.0 as i64, point.1 as i64
            ))?;
            self.pointer_command("m 0.5 0.5")?
        }
        self.position = point;
        Ok(())
    }
    pub(super) fn press(&mut self) -> Result<()> {
        self.pointer_command("p")?;
        self.held = true;
        Ok(())
    }
    pub(super) fn release(&mut self) -> Result<()> {
        self.pointer_command("r")?;
        self.held = false;
        Ok(())
    }
}
