use super::*;

impl Driver {
    pub(super) fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        let mut text = String::from(
            "output HEADLESS-1 resolution 640x480\nxwayland disable\ndefault_border none\nfor_window \
                [app_id=\"org.quickshell\"] floating enable\n",
        );
        if self.opt.native_frame {
            text.push_str(
                "default_border normal 1\ndefault_floating_border normal 1\nfor_window \
                [app_id=\"org.quickshell\"] border normal 1\n",
            );
        }
        fs::write(&config, text)?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.start_sway(&sway, &config)?;
        self.discover_display()
    }
}
