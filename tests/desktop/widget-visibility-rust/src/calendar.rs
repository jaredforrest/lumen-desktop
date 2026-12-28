use super::*;
impl Driver {
    pub(super) fn global(&mut self) -> Result<()> {
        self.ipc("preference", &["reduceTransparency", "false"])?;
        self.appearance("dark", json!({"textScale":1.5,"reduceTransparency":true}))?;
        self.wait_for("global opaque widgets", || {
            let state = self.state()?;
            all_rows(&state, |row| {
                row["opaque"] == true && row["alpha"] == 1 && row["opacity"] == 1
            })
        })?;
        Ok(())
    }
    pub(super) fn keys(&mut self) -> Result<()> {
        let mut before = action_count(&self.state()?)?;
        for size in ["small", "medium", "large"] {
            let calendar = format!("calendar-{size}");
            let focus_name = if size == "small" {
                "widget-calendar-content"
            } else {
                "calendar-grid"
            };
            self.click(self.point(&calendar, "HEADLESS-1", focus_name, 0.1, 0.1)?)?;
            self.ipc("focusRelated", &[&calendar, "HEADLESS-1"])?;
            pause(200);
            let state = self.state()?;
            let widget = row(&state, &calendar)?;
            self.bounds(widget, size)?;
            self.key(&["-k", "space"])?;
            require(
                action_count(&self.state()?)? == before + 1,
                format!("Calendar {size} keyboard action missing"),
            )?;
            before += 1;
            self.clock_action(size, before)?;
            before += 2;
        }
        Ok(())
    }
    pub(super) fn style(&mut self) -> Result<()> {
        self.call(
            "grim",
            &[self
                .out
                .join("enlarged-opaque.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        let style = self.ipc_json("dayStyle", &[])?;
        require(
            number(&style, "font")? >= 18. && contrast(&style)? >= 4.5,
            format!("Dark enlarged contrast: {style}"),
        )?;
        self.appearance("light", json!({"textScale":1.5,"reduceTransparency":true}))?;
        self.wait_for("light palette", || {
            Ok(self.ipc_json("dayStyle", &[])?["foreground"] == "#ffffff")
        })?;
        let style = self.ipc_json("dayStyle", &[])?;
        require(
            contrast(&style)? >= 4.5,
            format!("Light enlarged contrast: {style}"),
        )?;
        self.colour_capture("enlarged-light-monochrome.png", false)?;
        Ok(())
    }
}
impl Driver {
    fn bounds(&mut self, widget: &Value, size: &str) -> Result<()> {
        require(
            number(&widget["related"], "y")? >= number(widget, "y")?
                && number(&widget["related"], "y")? + number(&widget["related"], "height")?
                    <= number(widget, "y")? + number(widget, "height")?,
            format!("Related link outside {size} widget: {widget}"),
        )?;
        Ok(())
    }
}
impl Driver {
    fn clock_action(&mut self, size: &str, before: usize) -> Result<()> {
        let clock = format!("clock-{size}");
        self.click(self.point(&clock, "HEADLESS-2", "widget-clock-content", 0.5, 0.5)?)?;
        self.ipc("focusClock", &[&clock, "HEADLESS-2"])?;
        self.key(&["-k", "space"])?;
        require(
            action_count(&self.state()?)? == before + 2,
            format!("Clock {size} keyboard action missing"),
        )?;
        Ok(())
    }
}
