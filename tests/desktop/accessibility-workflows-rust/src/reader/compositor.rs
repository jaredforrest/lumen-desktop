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
        self.launch_sway(&config_path)?;
        self.launch(
            &["wtype".into(), "-s".into(), "30000".into()],
            "keyboard.log",
        )?;
        Ok(())
    }
}
