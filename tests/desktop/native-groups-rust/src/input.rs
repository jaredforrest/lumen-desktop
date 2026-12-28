use super::*;

impl Context {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut all = vec![
            "-p",
            self.qml.to_str().ok_or("QML path not UTF-8")?,
            "ipc",
            "call",
            "groupAudit",
            method,
        ];
        all.extend(args);
        self.named("quickshell", &all)
    }
    pub(super) fn ui(&self) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc("status", &[])?)?;
        save(&self.opt.output.join("last-ui.json"), &value)?;
        Ok(value)
    }
    pub(super) fn surface(&self, output: &str) -> Result<Option<Value>> {
        Ok(self.ui()?["surfaces"]
            .as_array()
            .ok_or("Surfaces missing")?
            .iter()
            .find(|s| s["output"] == output)
            .cloned())
    }
    pub(super) fn pointer_start(&mut self) -> Result<()> {
        let tool = self.opt.pointer.clone();
        let index = self.launch(&tool, &["pointer", "move", "0", "0"], "pointer.log", true)?;
        self.pointer = Some(index);
        Ok(())
    }
    pub(super) fn pointer_event(&mut self, command: &str) -> Result<()> {
        self.write(
            self.pointer.ok_or("Pointer not started")?,
            &format!("{command}\n"),
        )?;
        pause(70);
        Ok(())
    }
    pub(super) fn move_pointer(&mut self, x: f64, y: f64) -> Result<()> {
        if self.held {
            self.pointer_event(&format!(
                "m {} {}",
                x - self.position.0,
                y - self.position.1
            ))?;
        } else {
            self.sway(
                &format!("seat seat0 cursor set {} {}", x as i64, y as i64),
                true,
            )?;
            self.pointer_event("m 0.5 0.5")?;
        }
        self.position = (x, y);
        Ok(())
    }
    pub(super) fn press(&mut self) -> Result<()> {
        self.pointer_event("p")?;
        self.held = true;
        Ok(())
    }
    pub(super) fn release(&mut self) -> Result<()> {
        self.pointer_event("r")?;
        self.held = false;
        Ok(())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.named("wtype", args)?;
        Ok(())
    }
    pub(super) fn picture(&self, name: &str) -> Result<()> {
        self.named("grim", &[&text(&self.opt.output.join(name))])?;
        Ok(())
    }
    pub(super) fn result(&self, checks: &[&str]) -> Result<()> {
        save(
            &self.opt.output.join("result.json"),
            &json!({"passed":true,"checks":checks}),
        )
    }
}
