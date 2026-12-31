use super::*;

impl Driver {
    pub(super) fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        let mut text = String::from(
            "output HEADLESS-1 resolution 640x480\nxwayland disable\ndefault_border none\nfor_window \
                [app_id=\"org.quickshell\"] floating enable\n",
        );
        if self.opt.native_frame {
            text.push_str("default_border normal 1\ndefault_floating_border normal 1\nfor_window \
                [app_id=\"org.quickshell\"] border normal 1\n");
        }
        fs::write(&config, text)?;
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
        Ok(())
    }
}
