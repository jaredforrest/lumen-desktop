use super::*;
impl Driver {
    pub(super) fn start(&mut self) -> Result<()> {
        self.compositor()?;
        let sock = wait("Sway IPC", || {
            first_file(&self.runtime, "sway-ipc", ".lock")
        })?;
        let display = wait("Wayland display", || {
            first_file(&self.runtime, "wayland-", ".lock")
        })?;
        self.vars
            .insert("SWAYSOCK".into(), sock.display().to_string());
        self.vars.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Display name missing")?
                .to_string_lossy()
                .into(),
        );
        self.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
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
        self.wait_for("input window", || Ok(self.window().is_ok()))?;
        self.ipc("refresh", &[])?;
        self.wait_for("keyboard row", || {
            let state = self.state()?;
            Ok(state["ready"] == true
                && state["rows"].as_array().is_some_and(|rows| {
                    rows.iter().any(|row| row["identity"]["type"] == "keyboard")
                }))
        })?;
        self.ipc("selectKeyboard", &[])?;
        pause(100);
        Ok(())
    }
}
impl Driver {
    fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border \
                pixel 0\n",
        )?;
        let sway = resolve_command(
            &self.opt.sway,
            self.vars.get("PATH").ok_or("Packaged PATH missing")?,
        )?;
        self.launch(
            &sway,
            &[
                "--unsupported-gpu",
                "-c",
                config.to_str().ok_or("Non-UTF8 Sway config")?,
            ],
            "sway.log",
        )?;
        Ok(())
    }
}
