use super::*;
impl Driver {
    pub(super) fn finish(&self, mut checks: Vec<String>) -> Result<()> {
        self.controls()?;
        self.accounts()?;
        self.wallpaper()?;
        self.calendar_popover()?;
        self.popover_scales()?;
        self.file_scales()?;
        if self.opt.effects {
            checks.push("Transparent popup pixels do not blur the desktop outside content".into());
        }
        if let Some(tool) = &self.opt.drag_pointer {
            self.drag_checks(tool, &mut checks)?;
        }
        if self.opt.desktop_widgets {
            self.run_command("swaymsg", &["[app_id=\"org.quickshell\"] move scratchpad"])?;
            thread::sleep(Duration::from_millis(500));
            self.capture("desktop-widgets-painted.png")?;
        }
        self.logs(&mut checks)?;
        save_json(
            &self.run.join("result.json"),
            &json!({"passed":true,"assets":self.assets.display().to_string(),"checks":checks}),
        )?;
        println!("{}", self.run.join("result.json").display());
        Ok(())
    }
    pub(super) fn controls(&self) -> Result<()> {
        self.key(&["-k", "Escape"])?;
        self.ipc("menu", &["Controls"])?;
        self.wait_for("Controls menu", || {
            Ok(self.ipc_json("layout", &[])?[0]["menu"] == "Controls")
        })?;
        require(
            self.ipc_json("layout", &[])?[0]["scrollY"] == 0,
            "Control Centre retained panel scroll",
        )?;
        thread::sleep(Duration::from_millis(500));
        self.capture("controls.png")?;
        self.key(&["-k", "Escape"])?;
        self.ipc("menu", &["Launcher"])?;
        thread::sleep(Duration::from_millis(500));
        self.capture("search.png")?;
        self.key(&["-k", "Escape"])?;
        Ok(())
    }
    pub(super) fn accounts(&self) -> Result<()> {
        self.ipc("settings", &["Internet Accounts"])?;
        self.wait_for("Calendar Accounts", || {
            Ok(self.ipc_json("settingsStatus", &[])?["page"] == "Internet Accounts")
        })?;
        self.capture("calendar-accounts.png")?;
        self.key(&["-k", "Escape"])?;
        self.ipc("notificationCentre", &["open"])?;
        thread::sleep(Duration::from_millis(500));
        self.capture("calendar-wallpaper.png")?;
        self.ipc("notificationCentre", &["close"])?;
        Ok(())
    }
    pub(super) fn wallpaper(&self) -> Result<()> {
        let mut ppm = b"P6\n64 64\n255\n".to_vec();
        for y in 0..64 {
            for x in 0..64 {
                ppm.extend_from_slice(if (x / 4 + y / 4) % 2 == 1 {
                    &[40, 90, 130]
                } else {
                    &[220, 180, 140]
                });
            }
        }
        let pattern = self.run.join("checker.ppm");
        write(&pattern, ppm)?;
        self.run_command(
            "swaymsg",
            &[&format!("output HEADLESS-1 bg {} tile", pattern.display())],
        )?;
        thread::sleep(Duration::from_millis(300));
        self.capture("calendar-before.png")?;
        Ok(())
    }
    pub(super) fn calendar_popover(&self) -> Result<()> {
        self.ipc("notificationCentre", &["open"])?;
        self.ipc("notificationCentre", &["open"])?;
        thread::sleep(Duration::from_millis(500));
        require(
            self.ipc_json("layout", &[])?[0]["menu"] == "Date",
            "Double notification open lost Date",
        )?;
        self.ipc("notificationCentre", &["close"])?;
        self.wait_for("Notification Centre close", || {
            Ok(self.ipc_json("layout", &[])?[0]["menu"] == "")
        })?;
        self.ipc("notificationCentre", &["open"])?;
        thread::sleep(Duration::from_millis(300));
        Ok(())
    }
}
