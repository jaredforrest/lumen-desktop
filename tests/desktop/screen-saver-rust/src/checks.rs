use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        self.preview()?;
        let mut checks = vec![
            "Actual owned Preview button starts and cancels decoration without enabling automatic idle activation",
        ];
        self.paint()?;
        self.keyboard()?;
        checks.push("Default-off decorative preview paints; first key is consumed, next key reaches restored \
            application focus");
        self.pointer()?;
        checks.push(
            "Dismissing pointer press/release does not trigger underlying application action",
        );
        self.motion()?;
        checks.push("Actual pointer motion dismisses decorative overlay");
        self.inhibit()?;
        checks.push(
            "Mapped real idle inhibitor prevents automatic activation beyond configured delay",
        );
        self.idle()?;
        checks.push("Actual idle-notify activation after inhibitor removal dismisses on input");
        let mut locker = self.lock()?;
        checks.push("Real session-lock protocol takes precedence; saver dismissal/start cannot unlock or bypass \
            authentication");
        self.unlock(&mut locker)?;
        checks.push("After protocol-authorized unlock decoration can be previewed again independently of disabled \
            automatic saver");
        require(
            read_json(&self.out.join("settings.json"))?["screenSaver"]
                == json!({"enabled":false,"idleSeconds":15,"motion":true}),
            "Final saver preferences changed",
        )?;
        self.logs()?;
        save_json(
            &self.out.join("result.json"),
            &json!({"passed":true,"checks":checks,"scope":"Private compositor, real idle inhibitor/input/session-lock \
                protocol; no host policy, credentials or live settings"}),
        )?;
        println!(
            "PASS native decorative saver, inhibitors, consumed dismissal and secure lock precedence"
        );
        Ok(())
    }
}
impl Driver {
    fn preview(&mut self) -> Result<()> {
        let initial = self.state()?;
        require(
            initial["preferences"]["enabled"] == false && initial["showing"] == false,
            format!("Saver unexpectedly active: {initial}"),
        )?;
        let preview = self.point("screen-saver-preview", 0.5, 0.5)?;
        self.click(preview)?;
        self.wait_for("preview showing", || Ok(self.state()?["showing"] == true))?;
        pause(200);
        self.key(&["-k", "Escape"])?;
        self.wait_for(
            "preview cancelled",
            || Ok(self.state()?["showing"] == false),
        )?;
        require(
            self.state()?["preferences"]["enabled"] == false,
            "Preview enabled automatic saver",
        )?;
        Ok(())
    }
    fn paint(&mut self) -> Result<()> {
        self.ipc("focusInput", &[])?;
        self.ipc("preview", &[])?;
        self.wait_for(
            "decorative preview",
            || Ok(self.state()?["showing"] == true),
        )?;
        pause(500);
        let dark = self.out.join("saver-dark.png");
        self.wait_for("painted saver", || {
            self.call("grim", &[dark.to_str().ok_or("Non-UTF8 capture")?])?;
            let (_, deviation) = screenshot_moments(&dark, [400, 780, 880, 860])?;
            Ok(deviation.iter().copied().fold(0., f64::max) > 5.)
        })?;
        let (center, _) = screenshot_moments(&dark, [640, 450, 641, 451])?;
        let (_, full_deviation) = screenshot_moments(&dark, [0, 0, 1280, 900])?;
        require(
            center.iter().copied().fold(f64::INFINITY, f64::min) >= 10.
                && full_deviation.iter().copied().fold(0., f64::max) > 5.,
            "Unpainted saver",
        )?;
        Ok(())
    }
    fn keyboard(&mut self) -> Result<()> {
        self.key(&["x"])?;
        self.wait_for("first key dismisses", || {
            Ok(self.state()?["showing"] == false)
        })?;
        require(
            self.state()?["text"] == "",
            "First dismissal key reached application",
        )?;
        self.key(&["y"])?;
        require(
            self.state()?["text"] == "y",
            "Second key did not reach restored focus",
        )?;
        Ok(())
    }
    fn pointer(&mut self) -> Result<()> {
        let button = self.point("underlying-button", 0.5, 0.5)?;
        self.move_to(button.0, button.1)?;
        self.ipc("preview", &[])?;
        self.wait_for("preview before pointer dismissal", || {
            Ok(self.state()?["showing"] == true)
        })?;
        pause(300);
        self.command("p")?;
        self.command("r")?;
        self.wait_for(
            "pointer dismissal",
            || Ok(self.state()?["showing"] == false),
        )?;
        require(
            self.state()?["clicks"] == 0,
            "Dismissing pointer activated underlying button",
        )?;
        self.click(button)?;
        require(
            self.state()?["clicks"] == 1,
            "Fresh pointer click did not activate underlying button",
        )?;
        Ok(())
    }
}
impl Driver {
    fn logs(&mut self) -> Result<()> {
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
        Ok(())
    }
}
