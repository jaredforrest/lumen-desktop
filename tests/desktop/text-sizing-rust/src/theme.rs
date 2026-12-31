use super::*;

impl Driver {
    pub(super) fn accent(&mut self) -> Result<()> {
        self.ipc("navigate", &["Appearance"])?;
        self.ipc("focus", &["settings-accent-green"])?;
        pause(150);
        let accent = self.ipc_json("geometry", &["settings-accent-green"])?;
        require(
            number(&accent, "x")? + number(&accent, "width")?
                <= number(&self.state()?, "width")? - 24.,
            format!("Accent control clipped: {accent}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn choices(&mut self) -> Result<()> {
        self.click(self.point("settings-accent-green", 0.5, 0.5)?)?;
        self.ipc("focus", &["settings-icon-choice-auto"])?;
        pause(150);
        let choices = self.ipc_json("geometry", &["settings-icon-style-choices"])?;
        let description = self.ipc_json("geometry", &["settings-icon-style-description"])?;
        let card = self.ipc_json("geometry", &["settings-icon-style-card"])?;
        require(
            number(&description, "y")? >= number(&choices, "y")? + number(&choices, "height")? + 9.
                && number(&description, "y")? + number(&description, "height")?
                    <= number(&card, "y")? + number(&card, "height")? - 13.,
            format!("Icon style overlap: {choices} {description} {card}"),
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn dark(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.key(&["-k", "Tab"])?;
        self.wait_for("dark icon focus", || {
            Ok(self.state()?["focus"] == "settings-icon-choice-dark")
        })?;
        let state = self.state()?;
        require(
            focus_visible(&state)?,
            format!("Icon style focus clipped: {state}"),
        )?;
        self.call(
            "grim",
            &[self
                .out
                .join("settings-appearance-enlarged.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        checks.push(
            "Enlarged Appearance options grow without overlapping explanatory text and remain keyboard reachable");
        Ok(())
    }
}

impl Driver {
    pub(super) fn verify_paint(&mut self) -> Result<()> {
        self.ipc("navigate", &["Accessibility"])?;
        self.ipc("focus", &["settings-reduce-motion"])?;
        pause(100);
        self.appearance("light", 1.5)?;
        pause(300);
        self.call(
            "grim",
            &[self
                .out
                .join("settings-enlarged-light.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        let window = self.window()?;
        let rect = &window["rect"];
        let crop = [
            (number(rect, "x")? + 200.) as usize,
            (number(rect, "y")? + 70.) as usize,
            (number(rect, "x")? + number(rect, "width")? - 15.) as usize,
            (number(rect, "y")? + number(rect, "height")? - 15.) as usize,
        ];
        let (means, deviations) =
            screenshot_moments(&self.out.join("settings-enlarged-dark.png"), crop)?;
        require(
            means.into_iter().fold(0., f64::max) > 10.
                && deviations.into_iter().fold(0., f64::max) > 2.,
            "Blank Settings interior",
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn report(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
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
            &json!({
                "passed":true,"checks":checks,"final":self.state()?,
                "scope":"Actual owned Settings with disposable preference backend, genuine nested keyboard and \
                    pointer; no live changes"
            }),
        )?;
        println!("PASS native enlarged Settings focus, scroll and pointer reachability");
        Ok(())
    }
}
