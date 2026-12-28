use super::*;
impl Driver {
    pub(super) fn select(&mut self) -> Result<usize> {
        let before = action_count(&self.state()?)?;
        self.click(self.point(
            "calendar-large",
            "HEADLESS-1",
            "calendar-day-2026-11-02",
            0.5,
            0.5,
        )?)?;
        self.wait_for("manual calendar selection", || {
            Ok(row(&self.state()?, "calendar-large")?["selected"] == "2026-11-02")
        })?;
        require(
            action_count(&self.state()?)? == before,
            "Calendar day opened an action",
        )?;
        Ok(before)
    }
    pub(super) fn hide(&mut self, before: usize) -> Result<()> {
        self.ipc("preference", &["desktopVisible", "false"])?;
        self.wait_for("hidden widgets", || {
            Ok(all_rows(&self.state()?, |row| row["visible"] == false)?)
        })?;
        let background_clicks = number(&self.state()?, "backgroundClicks")?;
        self.click(self.point("calendar-small", "HEADLESS-1", "", 0.5, 0.5)?)?;
        self.wait_for("background click through hidden widget", || {
            Ok(number(&self.state()?, "backgroundClicks")? == background_clicks + 1.)
        })?;
        require(
            action_count(&self.state()?)? == before,
            "Hidden widget accepted click",
        )?;
        self.show_widgets()?;
        Ok(())
    }
    pub(super) fn move_display(&mut self) -> Result<()> {
        self.ipc("update", &["calendar-small", "{\"output\":\"HEADLESS-2\"}"])?;
        self.wait_for("calendar moved to output two", || {
            let state = self.state()?;
            Ok(rows(&state)?
                .iter()
                .any(|r| r["id"] == "calendar-small" && r["output"] == "HEADLESS-2"))
        })?;
        require(
            !rows(&self.state()?)?
                .iter()
                .any(|r| r["id"] == "calendar-small" && r["output"] == "HEADLESS-1"),
            "Old output retained moved widget",
        )?;
        self.ipc("update", &["calendar-small", "{\"output\":\"HEADLESS-1\"}"])?;
        self.wait_for("calendar moved to output one", || {
            let state = self.state()?;
            Ok(rows(&state)?
                .iter()
                .any(|r| r["id"] == "calendar-small" && r["output"] == "HEADLESS-1"))
        })?;
        Ok(())
    }
    pub(super) fn opaque(&mut self) -> Result<()> {
        self.ipc("preference", &["desktopColor", "\"monochrome\""])?;
        self.ipc("preference", &["reduceTransparency", "true"])?;
        self.wait_for("opaque widget materials", || {
            let state = self.state()?;
            all_rows(&state, |row| {
                row["opaque"] == true && row["alpha"] == 1 && row["opacity"] == 1
            })
        })?;
        Ok(())
    }
    pub(super) fn opaque_pixels(&mut self) -> Result<()> {
        self.capture_until("opaque-monochrome.png", |image| {
            let mut mismatches = self.clock_painted(image)?;
            let state = self.state()?;
            for id in ["calendar-large", "clock-large"] {
                let widget = row(&state, id)?;
                let pixel = image.pixel(
                    number(widget, "screenX")? + number(widget, "x")? + 130.,
                    number(widget, "screenY")? + number(widget, "y")? + 15.,
                )?;
                if pixel
                    .iter()
                    .zip([40, 40, 43])
                    .any(|(actual, expected)| (*actual as i32 - expected).abs() > 2)
                {
                    mismatches.push(json!({"output":widget["output"],"widget":id,
                        "pixel":pixel,"expected":[40,40,43],"tolerance":2}));
                }
            }
            Ok(mismatches)
        })?;
        Ok(())
    }
}
impl Driver {
    fn show_widgets(&mut self) -> Result<()> {
        self.ipc("preference", &["desktopVisible", "true"])?;
        self.wait_for("visible widgets", || {
            Ok(all_rows(&self.state()?, |row| row["visible"] == true)?)
        })?;
        require(
            row(&self.state()?, "calendar-large")?["selected"] == "2026-11-02",
            "Manual selection lost after hiding widgets",
        )?;
        Ok(())
    }
}
