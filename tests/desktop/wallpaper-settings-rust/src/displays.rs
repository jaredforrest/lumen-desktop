use super::*;
impl Driver {
    pub(super) fn fractional(&mut self) -> Result<()> {
        self.call(
            "swaymsg",
            &[
                "[app_id=\"org.quickshell\"]",
                "move",
                "container",
                "to",
                "output",
                "HEADLESS-1",
            ],
        )?;
        pause(1000);
        let second = self.out.join("second-display.png");
        self.call(
            "grim",
            &[
                "-o",
                "HEADLESS-2",
                second.to_str().ok_or("Non-UTF8 capture")?,
            ],
        )?;
        let sample = whole_image_mean(&second)?;
        require(
            sample[2] > 150. && sample[0] < 60.,
            format!("Blue image not painted on second output: {sample:?}"),
        )?;
        Ok(())
    }
    pub(super) fn saved(&mut self, blue: &Path, red: &Path) -> Result<Vec<u8>> {
        let pane = self.out.join("chooser-pane-dark.png");
        self.call(
            "grim",
            &["-o", "HEADLESS-1", pane.to_str().ok_or("Non-UTF8 capture")?],
        )?;
        let saved = fs::read(self.out.join("settings.json"))?;
        let saved_text = String::from_utf8(saved.clone())?;
        require(
            saved_text.contains(&blue.display().to_string())
                && !saved_text.contains(&red.display().to_string()),
            "Saved wallpaper selected wrong image",
        )?;
        Ok(saved)
    }
    pub(super) fn fallback(&mut self, blue: &Path) -> Result<()> {
        let watcher = resolve_command(
            Path::new("lumen-wallpaper-settings"),
            self.vars.get("PATH").ok_or("PATH missing")?,
        )?;
        self.launch(&watcher, &["watch"], "wallpaper-watcher.log")?;
        pause(400);
        fs::remove_file(&blue)?;
        pause(2500);
        let fallback = self.out.join("fallback.png");
        self.call(
            "grim",
            &[
                "-o",
                "HEADLESS-2",
                fallback.to_str().ok_or("Non-UTF8 capture")?,
            ],
        )?;
        let sample = whole_image_mean(&fallback)?;
        require(
            sample[0] > 150. && sample[2] < 60.,
            format!("Fallback not painted: {sample:?}"),
        )?;
        Ok(())
    }
    pub(super) fn reconnect(&mut self, saved: Vec<u8>) -> Result<()> {
        require(
            fs::read(self.out.join("settings.json"))? == saved,
            "Output reconnect changed saved wallpaper",
        )?;
        self.ipc("refresh", &[])?;
        self.wait_for("fallback in wallpaper state", || {
            Ok(self.state()?["ready"] == true
                && self.state()?["rows"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|row| row["fallback"] == true)))
        })?;
        Ok(())
    }
    pub(super) fn light(&mut self) -> Result<()> {
        let palette = read_json(&self.out.join("assets/appearance/palette.json"))?;
        let appearance = self.out.join("appearance.json");
        save_json(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
        )?;
        pause(500);
        let light = self.out.join("pane-light.png");
        self.call(
            "grim",
            &[
                "-o",
                "HEADLESS-1",
                light.to_str().ok_or("Non-UTF8 capture")?,
            ],
        )?;
        Ok(())
    }
}
