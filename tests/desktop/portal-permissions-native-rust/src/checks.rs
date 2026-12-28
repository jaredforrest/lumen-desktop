use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        self.request()?;
        self.denied()?;
        let mut checks = vec![
            "Actual pointer action and exact-target confirmation change only the intended provider decision",
        ];
        self.palette()?;
        checks.push("Actual light/dark pane paints readable interior after live palette changes");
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
        require(
            fs::read_to_string(self.out.join("provider.log"))?.is_empty(),
            "Permission provider logged an error",
        )?;
        save_json(
            &self.out.join("result.json"),
            &json!({
                "passed":true,"checks":checks,"final":self.state()?,
                "scope":"Private D-Bus provider and genuine nested pointer; no account grants or live input"
            }),
        )?;
        println!("PASS native permission confirmation and painted light/dark pane");
        Ok(())
    }
}
impl Driver {
    fn request(&mut self) -> Result<()> {
        let camera = self.camera("org.example.First")?;
        let id = camera["id"].as_str().ok_or("Camera ID missing")?.to_owned();
        self.click(self.point(&format!("portal-permission-deny-{id}"), 0.5, 0.5)?)?;
        self.wait_for("permission confirmation", || {
            Ok(!self.state()?["pending"].is_null())
        })?;
        let state = self.state()?;
        require(
            state["pending"]["id"] == id
                && self.camera("org.example.First")?["decision"] == "Allowed",
            format!("Permission confirmation target or early decision: {state}"),
        )?;
        self.call(
            "grim",
            &[self
                .out
                .join("confirmation-dark.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        Ok(())
    }
    fn denied(&mut self) -> Result<()> {
        self.click(self.point("portal-permission-confirm", 0.5, 0.5)?)?;
        self.wait_for("permission denied", || {
            Ok(self.state()?["ready"] == true
                && self.camera("org.example.First")?["decision"] == "Denied")
        })?;
        let state = self.state()?;
        require(
            state["error"].as_str().is_some_and(str::is_empty)
                && state["message"]
                    .as_str()
                    .is_some_and(|v| v.contains("Existing capture may continue")),
            format!("Permission response: {state}"),
        )?;
        require(
            self.camera("org.example.Second")?["decision"] == "Denied",
            "Unrelated permission changed",
        )?;
        Ok(())
    }
    fn palette(&mut self) -> Result<()> {
        for mode in ["dark", "light"] {
            self.change_mode(mode)?;
            let screenshot = self.out.join(format!("permissions-{mode}.png"));
            self.call("grim", &[screenshot.to_str().ok_or("Non-UTF8 screenshot")?])?;
            let window = self.window()?;
            let rect = &window["rect"];
            let crop = [
                (number(rect, "x")? + 10.) as usize,
                (number(rect, "y")? + 20.) as usize,
                (number(rect, "x")? + number(rect, "width")? - 10.) as usize,
                (number(rect, "y")? + number(rect, "height")? - 10.) as usize,
            ];
            let (means, deviations) = screenshot_moments(&screenshot, crop)?;
            require(
                means.into_iter().fold(0., f64::max) > 10.
                    && deviations.into_iter().fold(0., f64::max) > 2.,
                format!("Blank {mode} permission pane"),
            )?;
        }
        Ok(())
    }
}
impl Driver {
    fn change_mode(&mut self, mode: &str) -> Result<()> {
        self.appearance(mode)?;
        self.wait_for("live palette", || {
            Ok(self.state()?["dark"] == (mode == "dark"))
        })?;
        pause(250);
        Ok(())
    }
}
