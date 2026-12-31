use super::{Core, Effects, Result, monotonic};
impl Core {
    pub fn close_notification(&mut self, id: u32, sender: &str) -> Result<Effects> {
        let mut effects = Effects::default();
        if let Some(index) = self
            .rows
            .iter()
            .position(|row| row.id == id && row.active && row.sender == sender)
        {
            self.close_index(index, 3, false, &mut effects);
            self.save()?;
        }
        Ok(effects)
    }
    pub fn tick(&mut self) -> Result<Effects> {
        let now = monotonic();
        let mut effects = Effects::default();
        let previous = self.dnd;
        let expired = self.focus.expire()?;
        self.dnd = self.focus.active();
        if expired || previous != self.dnd {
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
            effects.changed = true;
        }
        let mut index = 0;
        while index < self.rows.len() {
            if self.rows[index].deadline > 0. && now >= self.rows[index].deadline {
                let retained = !self.rows[index].transient;
                self.close_index(index, 1, retained, &mut effects);
                if !retained {
                    continue;
                }
            } else if self.rows[index].banner_deadline > 0.
                && now >= self.rows[index].banner_deadline
            {
                self.rows[index].banner = false;
                self.rows[index].banner_deadline = 0.;
                effects.changed = true;
            }
            index += 1;
        }
        if effects.changed {
            self.save()?;
        }
        Ok(effects)
    }
    pub fn set_policy(&mut self, app: &str, policy: &str) -> Result<Effects> {
        if app.is_empty()
            || app.chars().count() > 255
            || !["banners", "silent", "off"].contains(&policy)
        {
            return Err("Invalid notification policy".into());
        }
        self.policies.insert(app.to_owned(), policy.to_owned());
        if policy != "banners" {
            for row in &mut self.rows {
                if (if row.desktop.is_empty() {
                    &row.app
                } else {
                    &row.desktop
                }) == app
                {
                    row.banner = false;
                }
            }
        }
        self.save()?;
        Ok(Effects {
            changed: true,
            ..Effects::default()
        })
    }
    pub fn owner_changed(&mut self, name: &str) -> Effects {
        let mut effects = Effects::default();
        let now = monotonic();
        for row in &mut self.rows {
            if row.held_by.as_deref() == Some(name) {
                if let Some(held) = row.held.take() {
                    row.banner_deadline = now + held;
                    row.held_by = None;
                    effects.changed = true;
                }
            }
            if row.sender == name && !row.actions.is_empty() {
                row.actions.clear();
                effects.changed = true;
            }
        }
        effects
    }
}
