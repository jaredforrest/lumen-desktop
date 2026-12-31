use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        let blue = self.out.join("blue $(echo injected); ' #.png");
        let red = self.out.join("red image.png");
        self.cancel()?;
        self.choose(&blue)?;
        let mut checks = vec![
            "Actual owned chooser cancel preserves settings; local image confirmation targets selected second \
                display only",
        ];
        self.fractional()?;
        checks.push("Second output at fractional scale paints selected blue image");
        let saved = self.saved(&blue, &red)?;
        self.fallback(&blue)?;
        checks.push(
            "Fresh provider after missing image uses readable installed fallback without changing saved reference");
        self.call("swaymsg", &["output", "HEADLESS-2", "disable"])?;
        pause(2500);
        self.call("swaymsg", &["output", "HEADLESS-2", "enable"])?;
        pause(2500);
        checks.push("Disconnected output is skipped and reconnect remains readable");
        self.reconnect(saved)?;
        self.light()?;
        checks.push("Owned controls repaint in light appearance without modifying selected images");
        let log = fs::read_to_string(self.out.join("shell.log"))?;
        for marker in [
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ] {
            require(!log.contains(marker), format!("QML error {marker}: {log}"))?;
        }
        save_json(
            &self.out.join("result.json"),
            &json!({"passed":true,"checks":checks,
                    "scope":"Isolated headless outputs, actual native chooser and synthetic images; no host settings"}),
        )?;
        println!("PASS native wallpaper chooser and per-display fallback");
        Ok(())
    }
}
impl Driver {
    fn cancel(&mut self) -> Result<()> {
        let chooser = self.point("wallpaper-choose", 0.5, 0.5)?;
        self.click(chooser)?;
        pause(500);
        let dark = self.out.join("owned-chooser-dark.png");
        self.call(
            "grim",
            &["-o", "HEADLESS-1", dark.to_str().ok_or("Non-UTF8 capture")?],
        )?;
        let rect = self.window()?["rect"].clone();
        let cx = (number(&rect, "x")? + number(&rect, "width")? / 2.).round() as usize;
        let cy = (number(&rect, "y")? + number(&rect, "height")? / 2.).round() as usize;
        let (interior, _) = screenshot_moments(&dark, [cx, cy, cx + 1, cy + 1])?;
        require(
            interior.iter().copied().fold(f64::INFINITY, f64::min) > 15.,
            "Unpainted chooser interior",
        )?;
        let cancel = self.point("wallpaper-image-cancel", 0.5, 0.5)?;
        self.click(cancel)?;
        require(
            read_json(&self.out.join("settings.json"))?["wallpaper"]
                .as_object()
                .is_none_or(|value| value.is_empty()),
            "Chooser cancel changed wallpaper settings",
        )?;
        Ok(())
    }
    fn choose(&mut self, blue: &Path) -> Result<()> {
        let chooser = self.point("wallpaper-choose", 0.5, 0.5)?;
        self.click(chooser)?;
        pause(400);
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[blue.to_str().ok_or("Non-UTF8 blue path")?])?;
        self.key(&["-k", "Return"])?;
        let confirm = self.point("wallpaper-image-confirm", 0.5, 0.5)?;
        self.click(confirm)?;
        self.wait_for("selected blue image", || {
            let state = self.state()?;
            Ok(state["ready"] == true
                && state["rows"].as_array().is_some_and(|rows| {
                    rows.iter()
                        .any(|row| row["image"] == blue.display().to_string())
                }))
        })?;
        require(
            self.state()?["error"].as_str().unwrap_or("").is_empty(),
            "Wallpaper settings error",
        )?;
        Ok(())
    }
}
