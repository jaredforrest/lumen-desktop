use super::*;
impl Driver {
    pub(super) fn check(&mut self) -> Result<()> {
        self.start()?;
        let mut checks = Vec::new();
        self.external_focus()?;
        checks.push("Actual external app focus makes automatic widgets monochrome/dim in painted pixels on both \
            displays; a dimmed calendar remains interactive and restores desktop focus");

        self.full_colour()?;
        self.monochrome()?;
        checks.push("Full colour and monochrome overrides remain explicit while app/desktop focus changes; automatic \
            restores full colour on desktop focus");

        let before = self.select()?;
        self.hide(before)?;
        checks.push("Hide releases widget input mask to background; showing preserves exact widget identity and manual \
            calendar selection");

        self.move_display()?;
        checks.push(
            "Per-display preference routes its selected widget to the chosen display and removes the old target");

        self.opaque()?;
        self.opaque_pixels()?;
        checks.push("Reduce Transparency makes calendar and clock outer materials fully opaque without opacity-based \
            dimming, confirmed by compositor pixels");

        self.global()?;
        self.keys()?;
        self.style()?;
        checks.push("At 150 percent text and global Reduce Transparency, all three supported calendar/clock sizes \
            retain reachable distinct pointer/keyboard actions; selected-day contrast passes in both live palettes");

        let final_state = self.final_state()?;
        save_json(
            &self.out.join("result.json"),
            &json!({
                "passed":true,"checks":checks,"final":final_state,
                "scope":"Two private native outputs, actual production focus bridge/external app, synthetic read-only \
                    calendars and disposable widget settings"
            }),
        )?;
        println!(
            "PASS native widget focus, colour, visibility, opaque material and enlarged controls"
        );
        Ok(())
    }
}
impl Driver {
    fn external_focus(&mut self) -> Result<()> {
        self.focus()?;
        self.dimmed()?;
        self.restore_focus()
    }
}
impl Driver {
    fn final_state(&self) -> Result<Value> {
        let log = fs::read_to_string(self.out.join("shell.log"))?;
        for marker in [
            "WARN scene:",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ] {
            require(!log.contains(marker), format!("QML error {marker}: {log}"))?;
        }
        let final_state = self.state()?;
        require(
            final_state["error"].as_str().is_some_and(str::is_empty),
            format!("Widget state error: {final_state}"),
        )?;
        Ok(final_state)
    }
}
