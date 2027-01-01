use super::*;

impl Driver {
    pub(super) fn launch_provider(&mut self, session: &BusConnection) -> Result<()> {
        let provider = fs::canonicalize(&self.opt.provider)?;
        self.launch(&provider, &[], "provider.log")?;
        self.wait_for("MPRIS mock control", || name_owned(session, CONTROL_NAME))?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 800x600\nxwayland disable\n",
        )?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.start_sway(&sway, &config)?;
        self.discover_display()?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn launch_shell(&mut self) -> Result<()> {
        self.launch(Path::new("wtype"), &["-s", "120000"], "keyboard.log")?;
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
        self.wait_for("no-service media state", || {
            Ok(self.state()?["title"] == "Not Playing")
        })?;
        Ok(())
    }
}
