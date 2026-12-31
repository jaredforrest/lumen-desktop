use super::{Core, Effects, Result, Value, json, monotonic};
impl Core {
    pub fn command(
        &mut self,
        data: &Value,
        sender: &str,
        owner_alive: impl Fn(&str) -> bool,
    ) -> Result<Effects> {
        let action = data["action"]
            .as_str()
            .ok_or("Missing notification action")?;
        let id = notification_id(data);
        let mut effects = Effects::default();
        if action == "hold" {
            self.hold(id, data, sender);
            return Ok(effects);
        }
        match action {
            "dnd" | "focus" => {
                self.apply_focus(action, data)?;
            }
            "seen" => {
                for row in &mut self.rows {
                    row.unread = false;
                    row.banner = false;
                }
            }
            "dismiss" => {
                self.dismiss(id, &mut effects);
            }
            "clear" => {
                self.clear(data, &mut effects);
            }
            "hide" => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
                    row.banner = false;
                }
            }
            "invoke" => {
                if !self.invoke(id, data, owner_alive, &mut effects) {
                    return Ok(effects);
                }
            }
            "policy" => return Err("Policy update requires settings transaction".into()),
            _ => (),
        }
        effects.changed = true;
        self.save()?;
        Ok(effects)
    }
    fn hold(&mut self, id: u32, data: &Value, sender: &str) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            if data["enabled"] == true && row.banner_deadline > 0. {
                row.held_by = Some(sender.into());
                row.held = Some((row.banner_deadline - monotonic()).max(1.));
                row.banner_deadline = 0.;
            } else if data["enabled"] == false {
                if let Some(held) = row.held.take() {
                    row.banner_deadline = monotonic() + held;
                    row.held_by = None;
                }
            }
        }
    }
    fn apply_focus(&mut self, action: &str, data: &Value) -> Result<()> {
        if action == "dnd" {
            let enabled = data["enabled"].as_bool().unwrap_or(!self.dnd);
            self.focus
                .command(&json!({"profile":if enabled {"quiet"} else {""}}))?;
        } else {
            self.focus.command(data)?;
        }
        self.dnd = self.focus.active();
        for row in &mut self.rows {
            if !self.focus.allows(
                if row.desktop.is_empty() {
                    &row.app
                } else {
                    &row.desktop
                },
                row.urgency,
            ) {
                row.banner = false;
            }
        }
        Ok(())
    }
    fn clear(&mut self, data: &Value, effects: &mut Effects) {
        let group = data["group"].as_str();
        let mut index = 0;
        while index < self.rows.len() {
            let row = &self.rows[index];
            let key = if row.desktop.is_empty() {
                &row.app
            } else {
                &row.desktop
            };
            if group.is_none_or(|group| key == group) {
                self.close_index(index, 2, false, effects);
            } else {
                index += 1;
            }
        }
    }
    fn invoke(
        &mut self,
        id: u32,
        data: &Value,
        owner_alive: impl Fn(&str) -> bool,
        effects: &mut Effects,
    ) -> bool {
        if let Some(index) = self.rows.iter().position(|row| row.id == id && row.active) {
            if data
                .get("delivery")
                .is_some_and(|value| value != &self.rows[index].delivery)
            {
                return false;
            }
            let key = data["key"].as_str().unwrap_or("default");
            let row = &self.rows[index];
            if row.actions.iter().any(|action| action.id == key) && owner_alive(&row.sender) {
                effects.invoked.push((id, key.to_owned()));
                if !row.resident {
                    self.close_index(index, 2, false, effects);
                }
            }
        }
        true
    }
}
fn notification_id(data: &Value) -> u32 {
    let id = data["id"]
        .as_u64()
        .filter(|id| *id <= u32::MAX as u64)
        .unwrap_or(0) as u32;
    id
}
impl Core {
    fn dismiss(&mut self, id: u32, effects: &mut Effects) {
        if let Some(index) = self.rows.iter().position(|row| row.id == id) {
            self.close_index(index, 2, false, effects);
        }
    }
}
