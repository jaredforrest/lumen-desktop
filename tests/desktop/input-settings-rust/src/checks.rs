use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        let (before, keyboard, previous) = self.keyboard()?;
        let after = self.slider()?;
        self.verify(before, after, &keyboard, previous.clone())?;
        let mut checks = vec![
            "Actual slider changes only the uniquely identified disposable keyboard and persists its previous value",
        ];
        let capture = self.out.join("input-keyboard-dark.png");
        self.call("grim", &[capture.to_str().ok_or("Non-UTF8 capture path")?])?;
        self.cancel()?;
        checks.push("Actual Forget confirmation can be cancelled without changing the profile or current device");
        self.restore(keyboard, previous)?;
        checks.push(
            "Actual Restore button reverses the device setting and removes its saved override",
        );
        self.paint(capture)?;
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
            &json!({"passed":true,"checks":checks,"final":self.state()?,"scope":"Genuine isolated compositor and \
                virtual keyboard/pointer; disposable settings adapter; no host device changes"}),
        )?;
        println!(
            "PASS native per-device input preference and reversal on disposable virtual keyboard"
        );
        Ok(())
    }
}
impl Driver {
    fn cancel(&mut self) -> Result<()> {
        let forget = self.point("input-forget-profile", 0.5, 0.5)?;
        self.click(forget)?;
        let cancel = self.point("input-forget-cancel", 0.5, 0.5)?;
        self.click(cancel)?;
        require(
            self.state()?["selected"]["saved"] == true,
            "Cancel changed saved profile",
        )?;
        Ok(())
    }
    fn restore(&mut self, keyboard: Value, previous: Value) -> Result<()> {
        let restore = self.point("input-restore-repeat_rate", 0.5, 0.5)?;
        self.click(restore)?;
        self.wait_for("restored keyboard repeat", || {
            Ok(self.state()?["ready"] == true && self.state()?["selected"]["saved"] == false)
        })?;
        let restored = self.inputs()?;
        let device = restored
            .as_array()
            .ok_or("Sway inputs not array")?
            .iter()
            .find(|device| device["identifier"] == keyboard["identifier"])
            .ok_or("Restored keyboard missing")?;
        require(
            device["repeat_rate"] == previous,
            "Restore did not reverse repeat rate",
        )?;
        Ok(())
    }
    fn paint(&mut self, capture: PathBuf) -> Result<()> {
        let window = self.window()?;
        let rect = &window["rect"];
        let crop = [
            (number(rect, "x")? + 10.) as usize,
            (number(rect, "y")? + 20.) as usize,
            (number(rect, "x")? + number(rect, "width")? - 10.) as usize,
            (number(rect, "y")? + number(rect, "height")? - 10.) as usize,
        ];
        let (means, deviations) = screenshot_moments(&capture, crop)?;
        require(
            means.iter().copied().fold(0., f64::max) > 10.
                && deviations.iter().copied().fold(0., f64::max) > 2.,
            "Blank input pane",
        )?;
        Ok(())
    }
}
impl Driver {
    fn verify(
        &mut self,
        before: Value,
        after: Value,
        keyboard: &Value,
        previous: Value,
    ) -> Result<()> {
        let changed = after
            .as_array()
            .ok_or("Sway inputs not array")?
            .iter()
            .find(|device| device["identifier"] == keyboard["identifier"])
            .ok_or("Keyboard identity lost")?;
        let state = self.state()?;
        require(
            changed["repeat_rate"] != previous && state["error"].as_str().unwrap_or("").is_empty(),
            format!("Keyboard override failed: {state}"),
        )?;
        self.unchanged(&before, &after)?;
        self.settings(&state, changed, previous)
    }
}
