use super::*;
impl Fixture {
    pub(super) fn record_case(
        &mut self,
        scale: f64,
        width: i64,
        height: i64,
        bottom: bool,
        identity: i64,
        frame_radius: f64,
    ) -> Result<Value> {
        let (current, status) = self.snapshot(bottom, identity)?;
        let display = self.output("HEADLESS-1")?;
        let image = self.options.output.join(format!(
            "edge-{scale}-{width}-{}.png",
            if bottom { 1 } else { 0 }
        ));
        let scene = Scene::new(&current, &display, &status, scale, frame_radius)?;
        let painted_samples = scene.paint(self, &image)?;
        let capture = Capture::read(&image)?;
        require(
            ((capture.width as i64) - integer(&display["current_mode"]["width"])?).abs() <= 1
                && ((capture.height as i64) - integer(&display["current_mode"]["height"])?).abs()
                    <= 1,
            "Capture dimensions differ from output",
        )?;
        let (painted, violations, left, top) = scene.inspect(&capture, self.options.effects)?;
        let mut record = json!({"scale":scale,"size":[width,height],"bottom":bottom,"status":status,
                "physicalOrigin":[left,top],"compositorRadius":frame_radius,"window":current,"output":display,
                "capture":image.display().to_string(),"painted":painted,"paintedSamples":painted_samples,
                "violations":violations});
        self.verify(&record, scale, painted, &violations)?;
        self.search(&status, &current["rect"], &current["window_rect"])?;
        if !bottom {
            self.scroll(scene.origin_x, scene.origin_y, &mut record)?;
        }
        Ok(record)
    }

    fn snapshot(&self, bottom: bool, identity: i64) -> Result<(Value, Value)> {
        self.shell("scroll", &[if bottom { "true" } else { "false" }])?;
        let current = self
            .window("System Settings")?
            .ok_or("Settings window missing")?;
        require(
            integer(&current["id"])? == identity,
            "Settings identity changed",
        )?;
        let status = self.state()?;
        require(
            boolean(&status["software"])? == (self.options.backend == "software"),
            format!("Graphics backend mismatch: {status}"),
        )?;
        require(
            boolean(&status["maskActive"])?
                == (!self.options.native_frame && self.options.backend == "opengl"),
            format!("Mask activation mismatch: {status}"),
        )?;
        Ok((current, status))
    }
}
impl Fixture {
    fn verify(
        &self,
        record: &Value,
        scale: f64,
        painted: usize,
        violations: &[Value],
    ) -> Result<()> {
        save(&self.options.output.join("last-state.json"), &record)?;
        require(
            painted as f64 > 100.0 * scale * scale,
            format!(
                "Insufficient vivid pixels: {}",
                serde_json::to_string(&record)?
            ),
        )?;
        require(
            violations.is_empty(),
            format!(
                "Vivid content outside frame: {}",
                serde_json::to_string(&record)?
            ),
        )?;
        Ok(())
    }
}
