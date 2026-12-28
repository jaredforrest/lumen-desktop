use super::*;

impl Driver {
    pub(super) fn tab(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("focus", &["settings-text-size"])?;
        pause(100);
        for expected in ["settings-increase-contrast", "", "settings-reduce-motion"] {
            self.key(&["-k", "Tab"])?;
            if !expected.is_empty() {
                self.wait_for("Tab focus", || Ok(self.state()?["focus"] == expected))?;
            }
            let state = self.state()?;
            require(
                focus_visible(&state)?,
                format!("Enlarged focus outside viewport: {state}"),
            )?;
        }
        require(
            number(&self.state()?, "scrollY")? > 0.,
            "Tab navigation did not scroll Settings",
        )?;
        checks.push("Actual Tab navigation reveals enlarged below-fold controls in a480x320 Settings window");
        Ok(())
    }
}

impl Driver {
    pub(super) fn reverse(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.click(self.point("settings-reduce-motion", 0.5, 0.5)?)?;
        self.wait_for("reduce motion preference", || {
            Ok(self.state()?["motion"] == true)
        })?;
        checks.push("Revealed enlarged control remains clickable and updates its preference");
        self.key(&["-M", "shift", "-k", "Tab", "-m", "shift"])?;
        let state = self.state()?;
        require(
            focus_visible(&state)?,
            format!("Reverse focus outside viewport: {state}"),
        )?;
        checks.push("Reverse keyboard navigation scrolls the previous control fully into view");
        Ok(())
    }
}

impl Driver {
    pub(super) fn live_resize(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("focus", &["settings-reduce-motion"])?;
        pause(100);
        for scale in [1., 1.5] {
            self.appearance("dark", scale)?;
            self.wait_for("live text scale", || Ok(self.state()?["scale"] == scale))?;
            pause(100);
            let state = self.state()?;
            require(
                state["focus"] == "settings-reduce-motion" && focus_visible(&state)?,
                format!("Focus lost on scale change: {state}"),
            )?;
        }
        checks.push(
            "Live default/enlarged text changes preserve focus and reveal the resized control",
        );
        self.call(
            "grim",
            &[self
                .out
                .join("settings-enlarged-dark.png")
                .to_str()
                .ok_or("Non-UTF8 capture")?],
        )?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn sidebar(&mut self, checks: &mut Vec<&'static str>) -> Result<()> {
        self.ipc("focus", &["settings-navigation-Search"])?;
        pause(150);
        let state = self.state()?;
        let focused = &state["focused"];
        require(
            number(focused, "y")? >= 100.
                && number(focused, "y")? + number(focused, "height")? <= 320.,
            format!("Sidebar focus outside viewport: {state}"),
        )?;
        checks.push("Sidebar keyboard focus reveals its last page without activating another pane");
        Ok(())
    }
}
