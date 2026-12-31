use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        let mut checks = Vec::new();
        self.sound()?;
        self.drag()?;
        checks.push("Modifier pointer drag reorders without activating a menu");
        self.keyboard_order()?;
        checks.push("Real keyboard reorder preserves focused item identity");
        self.escape()?;
        checks.push("Escape cancels modifier drag even after further held motion");
        self.outside()?;
        checks.push("Release outside strip cancels without activation or reorder");
        let saved = self.state()?["order"].clone();
        require(
            read_json(&self.out.join("order.json"))? == saved,
            "Order persistence changed presentation order",
        )?;
        checks.push("Presentation order write survives JSON persistence round trip");
        self.availability(&saved)?;
        checks.push(
            "Unavailable items retain saved slots and narrow overflow restores complete order",
        );
        self.capture()?;
        self.scale(&saved)?;
        checks.push("Fractional output scale preserves saved order and usable click target");
        self.check_log()?;
        let result = json!({"passed":true,"checks":checks,"final":self.state()?,
                "scope":"Genuine virtual modifier/pointer/keyboard in disposable compositor; no live user input"});
        save_json(&self.out.join("result.json"), &result)?;
        println!("PASS native status strip modifier pointer and keyboard reorder");
        Ok(())
    }
}
impl Driver {
    fn check_log(&mut self) -> Result<()> {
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
    fn sound(&mut self) -> Result<()> {
        let sound = self.point("status-item-sound", 0.5, 0.5)?;
        self.click(sound)?;
        self.wait_for("sound activation", || Ok(self.state()?["activations"] == 1))?;
        Ok(())
    }
    fn drag(&mut self) -> Result<()> {
        let first = self.point("status-item-battery", 0.5, 0.5)?;
        let last = self.point("status-item-search", 0.5, 0.5)?;
        self.move_to(last.0, last.1)?;
        self.key(&["-M", "logo"])?;
        self.command("p")?;
        for _ in 0..8 {
            self.command(&format!("m {} 0", (first.0 - last.0) / 8.))?;
        }
        self.command("r")?;
        self.key(&["-m", "logo"])?;
        let pointer_order = json!(["search", "battery", "sound", "focus", "controls"]);
        self.wait_for("pointer reorder", || {
            Ok(self.state()?["order"] == pointer_order)
        })?;
        require(
            self.state()?["activations"] == 1,
            "Pointer reorder activated item",
        )?;
        Ok(())
    }
    fn keyboard_order(&mut self) -> Result<()> {
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "Right", "-m", "shift", "-m", "ctrl",
        ])?;
        let keyboard_order = json!(["battery", "search", "sound", "focus", "controls"]);
        self.wait_for("keyboard reorder", || {
            Ok(self.state()?["order"] == keyboard_order)
        })?;
        Ok(())
    }
    fn escape(&mut self) -> Result<()> {
        let before = self.state()?["order"].clone();
        let search = self.point("status-item-search", 0.5, 0.5)?;
        self.move_to(search.0, search.1)?;
        self.key(&["-M", "logo"])?;
        self.command("p")?;
        self.command("m 50 0")?;
        self.key(&["-k", "Escape"])?;
        self.command("m 10 0")?;
        self.command("r")?;
        self.key(&["-m", "logo"])?;
        require(
            self.state()?["order"] == before,
            "Escape did not cancel drag",
        )?;
        Ok(())
    }
    fn outside(&mut self) -> Result<()> {
        let before = self.state()?["order"].clone();
        let search = self.point("status-item-search", 0.5, 0.5)?;
        self.move_to(search.0, search.1)?;
        self.key(&["-M", "logo"])?;
        self.command("p")?;
        self.command("m 0 60")?;
        self.command("r")?;
        self.key(&["-m", "logo"])?;
        let state = self.state()?;
        require(
            state["order"] == before && state["activations"] == 1,
            format!("Release outside changed state: {state}"),
        )?;
        Ok(())
    }
    fn availability(&mut self, saved: &Value) -> Result<()> {
        self.ipc("unavailable", &[])?;
        let state = self.state()?;
        require(
            state["order"] == *saved && state["visible"] == json!(["search", "sound", "controls"]),
            format!("Unavailable state: {state}"),
        )?;
        self.ipc("narrow", &[])?;
        let state = self.state()?;
        require(
            state["visible"] == json!(["sound", "controls"])
                && state["overflow"] == json!(["search"]),
            format!("Narrow state: {state}"),
        )?;
        self.ipc("restore", &[])?;
        let state = self.state()?;
        require(
            state["order"] == *saved
                && state["visible"]
                    .as_array()
                    .is_some_and(|items| items.len() == 5),
            format!("Restored state: {state}"),
        )?;
        Ok(())
    }
    fn capture(&mut self) -> Result<()> {
        let capture = self.out.join("status-strip.png");
        self.call("grim", &[capture.to_str().ok_or("Non-UTF8 capture path")?])?;
        let rect = self.window()?["rect"].clone();
        let crop = [
            (integer(&rect, "x")? + 20) as usize,
            (integer(&rect, "y")? + 40) as usize,
            (integer(&rect, "x")? + 210) as usize,
            (integer(&rect, "y")? + 64) as usize,
        ];
        let (mean, stdev) = screenshot_moments(&capture, crop)?;
        require(
            mean.iter().copied().fold(0., f64::max) > 10.
                && stdev.iter().copied().fold(0., f64::max) > 2.,
            "Blank status interior",
        )?;
        Ok(())
    }
    fn scale(&mut self, saved: &Value) -> Result<()> {
        self.call("swaymsg", &["output", "HEADLESS-1", "scale", "1.5"])?;
        pause(300);
        let state = self.state()?;
        require(
            state["order"] == *saved
                && state["visible"]
                    .as_array()
                    .is_some_and(|items| items.len() == 5),
            format!("Fractional scale changed state: {state}"),
        )?;
        let controls = self.point("status-item-controls", 0.5, 0.5)?;
        self.click(controls)?;
        self.wait_for("scaled controls activation", || {
            Ok(self.state()?["activations"] == 2)
        })?;
        Ok(())
    }
}
