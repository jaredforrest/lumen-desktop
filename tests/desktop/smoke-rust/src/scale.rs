use super::*;
impl Driver {
    pub(super) fn popover_scales(&self) -> Result<()> {
        for scale in ["1", "2"] {
            self.run_command("swaymsg", &[&format!("output HEADLESS-1 scale {scale}")])?;
            thread::sleep(Duration::from_millis(300));
            let layout = self.ipc_json("layout", &[])?[0].clone();
            require(
                number(&layout, "scale")? == 1.,
                format!("Popover scale changed: {layout}"),
            )?;
            require(
                number(&layout, "panelHeight")? <= number(&layout, "height")?
                    && number(&layout, "panelWidth")? <= number(&layout, "width")?,
                format!("Popover outside output: {layout}"),
            )?;
            let capture = format!("calendar-popover-scale-{scale}.png");
            self.capture(&capture)?;
            self.check_effects(scale, &capture)?;
        }
        Ok(())
    }
    pub(super) fn file_scales(&self) -> Result<()> {
        self.key(&["-k", "Escape"])?;
        for scale in ["1", "1.25", "1.5", "2"] {
            self.run_command("swaymsg", &[&format!("output HEADLESS-1 scale {scale}")])?;
            thread::sleep(Duration::from_millis(500));
            require(
                self.state()?["visible"] == true,
                "Files vanished after output scale",
            )?;
            self.capture(&format!("scale-{scale}.png"))?;
        }
        Ok(())
    }
    pub(super) fn logs(&self, checks: &mut Vec<String>) -> Result<()> {
        self.check_shell_log(&[
            "Failed to load configuration",
            "ReferenceError:",
            "TypeError:",
        ])?;
        let sway_log = fs::read_to_string(self.run.join("sway.log"))?;
        require(
            !sway_log.contains("Unknown/invalid command"),
            "Sway rejected a fixture command",
        )?;
        if self.opt.effects {
            for proof in [
                "Using software rendering",
                "Creating scenefx FX renderer",
                "FX RENDERER: Shaders Initialized Successfully",
                "Created GL FBO for buffer",
            ] {
                require(
                    sway_log.contains(proof),
                    format!("Effects renderer proof missing: {proof}"),
                )?;
            }
            checks.push(
                "Explicit software Scenefx renderer initialized FX shaders and effect framebuffers"
                    .into(),
            );
            for (image, area) in [
                ("files.png", [470, 260, 1000, 700]),
                ("controls.png", [1130, 100, 1420, 450]),
            ] {
                require(
                    self.screenshot_mean(image, area)?
                        > if self.opt.theme == "dark" { 25. } else { 60. },
                    format!("Incomplete effects interior: {image}"),
                )?;
            }
            checks.push("Effects captures contain rendered window and popup interiors".into());
        }
        Ok(())
    }
    fn check_effects(&self, scale: &str, capture: &str) -> Result<()> {
        if self.opt.effects && scale == "1" {
            let before = RgbImage::open(&self.run.join("calendar-before.png"))?;
            let after = RgbImage::open(&self.run.join(&capture))?;
            require(
                before.equal_crop(&after, [16, 800, 96, 880])?,
                "Popup blur changed desktop pixels outside content",
            )?;
        }
        Ok(())
    }
}
