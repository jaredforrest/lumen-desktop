use super::*;
impl Driver {
    pub(super) fn keyboard(&mut self) -> Result<(Value, Value, Value)> {
        let before = self.inputs()?;
        let keyboard = before
            .as_array()
            .ok_or("Sway inputs not array")?
            .iter()
            .find(|device| device["type"] == "keyboard")
            .ok_or("Virtual keyboard missing")?
            .clone();
        let previous = keyboard["repeat_rate"].clone();
        Ok((before, keyboard, previous))
    }
    pub(super) fn slider(&mut self) -> Result<Value> {
        let slider = self.point("input-slider-repeat_rate", 0.8, 0.5)?;
        self.click(slider)?;
        self.wait_for("saved keyboard override", || {
            Ok(self.state()?["ready"] == true && self.state()?["selected"]["saved"] == true)
        })?;
        let after = self.inputs()?;
        Ok(after)
    }
    pub(super) fn unchanged(&mut self, before: &Value, after: &Value) -> Result<()> {
        save_json(&self.out.join("devices-before.json"), &before)?;
        save_json(&self.out.join("devices-after.json"), &after)?;
        let before_other: Vec<_> = before
            .as_array()
            .unwrap()
            .iter()
            .filter(|device| device["type"] != "keyboard")
            .collect();
        let after_other: Vec<_> = after
            .as_array()
            .unwrap()
            .iter()
            .filter(|device| device["type"] != "keyboard")
            .collect();
        require(before_other == after_other, "Nonkeyboard device changed")?;
        Ok(())
    }
    pub(super) fn settings(
        &mut self,
        state: &Value,
        changed: &Value,
        previous: Value,
    ) -> Result<()> {
        let settings = read_json(&self.out.join("settings.json"))?;
        let selected_key = state["selected"]["key"]
            .as_str()
            .ok_or("Selected device key missing")?;
        let record = &settings["inputs"][selected_key];
        require(
            record["values"]["repeat_rate"] == changed["repeat_rate"]
                && record["baseline"]["repeat_rate"] == previous,
            format!("Settings record changed: {record}"),
        )?;
        Ok(())
    }
}
