use super::*;

impl Fixture {
    pub(super) fn pointer_command(&mut self, value: &str) -> Result<()> {
        let index = self.pointer.ok_or("Missing pointer")?;
        let pipe = self.processes[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Missing pointer pipe")?;
        writeln!(pipe, "{value}")?;
        pipe.flush()?;
        pause(120);
        Ok(())
    }
    pub(super) fn move_to(&mut self, x: f64, y: f64) -> Result<()> {
        let outputs = self.outputs()?;
        let active = outputs
            .as_array()
            .ok_or("Output list")?
            .iter()
            .filter(|row| row["active"] == true)
            .collect::<Vec<_>>();
        let min_x = active
            .iter()
            .filter_map(|row| row["rect"]["x"].as_i64())
            .min()
            .ok_or("No active output")?;
        let min_y = active
            .iter()
            .filter_map(|row| row["rect"]["y"].as_i64())
            .min()
            .ok_or("No active output")?;
        self.call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &((x - min_x as f64).round() as i64).to_string(),
                &((y - min_y as f64).round() as i64).to_string(),
            ],
        )?;
        self.pointer_command("m 0.5 0.5")
    }
    pub(super) fn click(&mut self, x: f64, y: f64) -> Result<()> {
        self.move_to(x, y)?;
        self.pointer_command("p")?;
        self.pointer_command("r")
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        pause(120);
        Ok(())
    }
    pub(super) fn preference(&self, value: &str, legacy: bool) -> Result<()> {
        let mut data: Value = serde_json::from_slice(&fs::read(&self.appearance)?)?;
        let mut pref = json!({"order":["battery","sound","focus","search","controls"],"hourCycle":"24",
                "showDate":true});
        if value == "automatic" || legacy {
            pref["fullscreenVisibility"] = json!(value);
        } else {
            pref["visibility"] = json!(value);
        }
        data["menuBarPreferences"] = pref;
        let pending = self.appearance.with_extension("new");
        save(&pending, &data)?;
        fs::rename(pending, &self.appearance)?;
        Ok(())
    }
}
