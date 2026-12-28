use super::*;

impl Harness {
    pub(super) fn reader_sway(&mut self, shortcut: Option<&Path>) -> Result<()> {
        let mut config =
            "output HEADLESS-1 resolution 1100x1000\nseat seat0 fallback true\n".to_string();
        if let Some(path) = shortcut {
            config.push_str(&format!(
                "bindsym Mod4+Control+F8 exec {} where-am-i > {}\n",
                path.display(),
                self.opt.output.join("shortcut-result.json").display()
            ));
        }
        let config_path = self.opt.output.join("sway.conf");
        fs::write(&config_path, config)?;
        self.launch(
            &[
                self.opt.sway.display().to_string(),
                "--unsupported-gpu".into(),
                "-c".into(),
                config_path.display().to_string(),
            ],
            "sway.log",
        )?;
        let runtime = self.runtime.clone();
        let socket = wait("private compositor", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .find(|path| {
                    path.file_name()
                        .is_some_and(|v| v.to_string_lossy().starts_with("sway-ipc."))
                }))
        })?;
        self.env
            .insert("SWAYSOCK".into(), socket.display().to_string());
        let display = wait("private display", || {
            Ok(fs::read_dir(&runtime)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock")))
        })?;
        self.env.insert("WAYLAND_DISPLAY".into(), display);
        self.launch(
            &["wtype".into(), "-s".into(), "30000".into()],
            "keyboard.log",
        )?;
        Ok(())
    }
}
