use super::*;

impl Driver {
    pub(super) fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border \
                pixel 0\n",
        )?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.start_sway(&sway, &config)?;
        self.discover_display()?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn input(&mut self) -> Result<()> {
        let qml = self.qml.to_str().ok_or("Non-UTF8 QML path")?.to_owned();
        self.launch(Path::new("quickshell"), &["-p", &qml], "shell.log")?;
        self.wait_for("enlarged Settings", || {
            let state = self.state()?;
            Ok(state["ready"] == true && state["scale"] == 1.5)
        })?;
        self.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
        self.pointer = Some(Managed::launch(
            &self.opt.pointer_tool,
            &["pointer", "move", "0", "0"],
            &self.vars,
            &self.out.join("pointer.log"),
            true,
        )?);
        pause(200);
        Ok(())
    }
}
