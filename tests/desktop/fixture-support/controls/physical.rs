use super::*;

impl Driver {
    pub(super) fn launch_controls(&mut self, duration_ms: u64) -> Result<()> {
        self.discover_display()?;
        self.launch(Path::new("wtype"), &["-s", &duration_ms.to_string()], "keyboard.log")?;
        self.pointer = Some(Managed::launch(
            &self.opt.pointer_tool,
            &["pointer", "move", "0", "0"],
            &self.vars,
            &self.out.join("pointer.log"),
            true,
        )?);
        self.command("m 0.5 0.5")?;
        let qml = self.qml.to_str().ok_or("Non-UTF8 QML path")?.to_owned();
        self.launch(Path::new("quickshell"), &["-p", &qml], "shell.log")?;
        Ok(())
    }
}
