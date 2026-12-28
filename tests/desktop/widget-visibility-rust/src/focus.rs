use super::*;
impl Driver {
    pub(super) fn focus(&mut self) -> Result<()> {
        let initial = self.state()?;
        require(
            all_rows(&initial, |row| row["monochrome"] == false)?
                && all_rows(&initial, |row| row["opacity"] == 1)?,
            format!("Initial widget visibility: {initial}"),
        )?;
        self.call("swaymsg", &["focus", "output", "HEADLESS-1"])?;
        self.launch(
            Path::new("foot"),
            &[
                "--app-id=widget-focus-fixture",
                "--title=Widget Focus Fixture",
                "sleep",
                "120",
            ],
            "app.log",
        )?;
        Ok(())
    }
    pub(super) fn dimmed(&mut self) -> Result<()> {
        self.wait_for("external app focus", || {
            let state = self.state()?;
            Ok(number(&state, "windowId")? > 0.
                && all_rows(&state, |row| row["monochrome"] == true)?)
        })?;
        require(
            all_rows(&self.state()?, |row| {
                number(row, "opacity").is_ok_and(|v| v < 1.)
            })?,
            "Automatic app-focus widgets were not dimmed",
        )?;
        self.colour_capture("automatic-active-app.png", false)?;
        Ok(())
    }
    pub(super) fn restore_focus(&mut self) -> Result<()> {
        let before = action_count(&self.state()?)?;
        self.click(self.point(
            "calendar-large",
            "HEADLESS-1",
            "calendar-day-2026-11-02",
            0.5,
            0.5,
        )?)?;
        self.wait_for("desktop focus after calendar click", || {
            let state = self.state()?;
            Ok(state["windowId"] == 0 && all_rows(&state, |row| row["monochrome"] == false)?)
        })?;
        require(
            action_count(&self.state()?)? == before,
            "Calendar day opened an action",
        )?;
        self.refocus()?;
        Ok(())
    }
    pub(super) fn full_colour(&mut self) -> Result<()> {
        self.ipc("preference", &["desktopColor", "\"color\""])?;
        self.wait_for("full colour override", || {
            let state = self.state()?;
            Ok(all_rows(&state, |row| row["monochrome"] == false)?)
        })?;
        let state = self.state()?;
        require(
            number(&state, "windowId")? > 0. && all_rows(&state, |row| row["opacity"] == 1)?,
            format!("Full colour app focus: {state}"),
        )?;
        self.colour_capture("full-colour-active-app.png", true)?;
        Ok(())
    }
    pub(super) fn monochrome(&mut self) -> Result<()> {
        self.ipc("preference", &["desktopColor", "\"monochrome\""])?;
        self.wait_for("monochrome override", || {
            Ok(all_rows(&self.state()?, |row| row["monochrome"] == true)?)
        })?;
        self.click((1200., 500.))?;
        self.wait_for("desktop focus", || Ok(self.state()?["windowId"] == 0))?;
        require(
            all_rows(&self.state()?, |row| row["monochrome"] == true)?,
            "Monochrome override lost on desktop focus",
        )?;
        self.colour_capture("monochrome-desktop.png", false)?;
        self.automatic()?;
        Ok(())
    }
}
impl Driver {
    fn refocus(&mut self) -> Result<()> {
        self.call("swaymsg", &["[app_id=\"widget-focus-fixture\"]", "focus"])?;
        self.wait_for("app refocus", || {
            let state = self.state()?;
            Ok(number(&state, "windowId")? > 0.
                && all_rows(&state, |row| row["monochrome"] == true)?)
        })?;
        Ok(())
    }
}
impl Driver {
    fn automatic(&mut self) -> Result<()> {
        self.ipc("preference", &["desktopColor", "\"auto\""])?;
        self.wait_for("automatic desktop colour", || {
            Ok(all_rows(&self.state()?, |row| row["monochrome"] == false)?)
        })?;
        self.colour_capture("automatic-desktop.png", true)?;
        Ok(())
    }
}
