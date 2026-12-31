use super::*;
impl Driver {
    pub(super) fn camera(&self, app_id: &str) -> Result<Value> {
        let state = self.state()?;
        state["rows"]
            .as_array()
            .ok_or("Permission rows missing")?
            .iter()
            .find(|row| row["capability"] == "Camera" && row["appId"] == app_id)
            .cloned()
            .ok_or_else(|| fail(format!("Camera row missing for {app_id}: {state}")))
    }
    pub(super) fn appearance(&self, mode: &str) -> Result<()> {
        let palette = read_json(&self.out.join("assets/appearance/palette.json"))?;
        let pending = self.out.join("appearance.new");
        save_json(
            &pending,
            &json!({
                "font":palette["font"],"palette":palette[mode],"preferences":{}
            }),
        )?;
        fs::rename(pending, self.out.join("appearance.json"))?;
        Ok(())
    }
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
        let ready = self.out.join("provider-ready");
        let provider = fs::canonicalize(&self.opt.provider)?;
        self.launch(
            &provider,
            &["--ready", ready.to_str().ok_or("Non-UTF8 ready path")?],
            "provider.log",
        )?;
        self.wait_for("permission provider", || Ok(ready.exists()))?;
        let qml = self.qml.to_str().ok_or("Non-UTF8 QML path")?.to_owned();
        self.launch(Path::new("quickshell"), &["-p", &qml], "shell.log")?;
        self.wait_for("permission pane ready", || {
            Ok(self.state()?["ready"] == true)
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
impl Driver {
    fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border \
                pixel 0\n",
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
