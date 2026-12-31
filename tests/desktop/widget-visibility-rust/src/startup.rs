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
        self.wait_for("six loaded widgets", || {
            let state = self.state()?;
            Ok(rows(&state)?.len() == 6 && all_rows(&state, |row| row["loaded"] == true)?)
        })
    }
}
impl Driver {
    pub(super) fn appearance(&self, palette: &str, preferences: Value) -> Result<()> {
        let palettes = read_json(&self.out.join("assets/appearance/palette.json"))?;
        save_json(
            &self.out.join("appearance.json"),
            &json!({"font":palettes["font"],"palette":palettes[palette],"preferences":preferences}),
        )
    }
}
impl Driver {
    fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1280 \
                0\nxwayland disable\nfor_window [app_id=\"widget-focus-fixture\"] floating enable, resize set 260 160, \
                move position 1000 700\n",
        )?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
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
