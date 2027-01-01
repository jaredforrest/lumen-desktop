use super::*;
impl Driver {
    pub(super) fn start(&mut self) -> Result<()> {
        self.compositor()?;
        self.launch_controls(120000)?;
        self.wait_for("six loaded widgets", || {
            let state = self.state()?;
            Ok(rows(&state)?.len() == 6 && all_rows(&state, |row| row["loaded"] == true)?)
        })
    }
}
impl Driver {
    pub(super) fn appearance(&self, palette: &str, preferences: Value) -> Result<()> {
        let palettes = read_json(&self.out.join("assets/appearance/palette.json"))?;
        save_json(
            &self.out.join("appearance.json"),
            &json!({"font":palettes["font"],"palette":palettes[palette],"preferences":preferences}),
        )
    }
}
impl Driver {
    fn compositor(&mut self) -> Result<()> {
        let config = self.out.join("sway.conf");
        fs::write(
            &config,
            "output HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1280 \
                0\nxwayland disable\nfor_window [app_id=\"widget-focus-fixture\"] floating enable, resize set 260 160, \
                move position 1000 700\n",
        )?;
        let sway = resolve_command(&self.opt.sway, self.vars.get("PATH").ok_or("PATH missing")?)?;
        self.start_sway(&sway, &config)?;
        Ok(())
    }
}
#[path = "../../fixture-support/controls/physical.rs"]
mod physical;
