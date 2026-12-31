use super::{
    Core, Effects, LockAuthority, Result, ServiceState, Value, boot_time_ms, env, json,
    monotonic, policies, previews_allowed, read_settings,
};
impl ServiceState {
    pub(super) fn new(core: Core, settings: &Value) -> Result<Self> {
        let instance = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
            .map_err(|e| e.to_string())?
            .trim()
            .replace('-', "");
        let preview = settings["notifications"]["preview"]
            .as_str()
            .unwrap_or("when_unlocked")
            .to_owned();
        let focus_published = core.focus.state();
        let lock = LockAuthority::new();
        let signaled_lock = lock.facts().clone();
        Ok(Self {
            core,
            lock,
            signaled_lock,
            instance,
            revision: 0,
            preview,
            host_locked: env::var("LUMEN_LOCK_PREVIEWS").as_deref() == Ok("1"),
            preferences_checked: 0.0,
            preferences_dirty: false,
            focus_published,
        })
    }
    pub(super) fn refresh_preferences(&mut self) -> bool {
        let mut changed = false;
        match read_settings() {
            Ok(settings) => {
                let preview = settings["notifications"]["preview"]
                    .as_str()
                    .unwrap_or("when_unlocked");
                let preview = if matches!(preview, "always" | "when_unlocked" | "never") {
                    preview
                } else {
                    "never"
                };
                if self.preview != preview {
                    self.preview = preview.to_owned();
                    changed = true;
                }
                changed |= self.update_policies(&settings);
            }
            Err(_) => {
                if self.preview != "never" {
                    self.preview = "never".into();
                    changed = true;
                }
            }
        }
        // Snapshot readers must not consume a change that existing watchers
        // still need. Retain publication work until the emitting tick owns it.
        self.preferences_dirty |= changed;
        changed
    }
    pub(super) fn snapshot(&mut self) -> Value {
        self.refresh_preferences();
        let lock = self.lock.snapshot();
        let allowed = previews_allowed(&self.preview, &lock, self.host_locked);
        let mut state = self.core.state();
        if !allowed {
            if let Some(rows) = state["rows"].as_array_mut() {
                for row in rows {
                    row["summary"] = json!("Notification");
                    row["body"] = json!("");
                    row["image"] = json!("");
                    row["icon"] = json!("");
                    row["actions"] = json!([]);
                }
            }
        }
        self.revision += 1;
        state["instance"] = json!(self.instance);
        state["revision"] = json!(self.revision);
        state["commandUntil"] = json!(boot_time_ms() + 1000);
        state["lock"] = lock;
        state["previewsVisible"] = json!(allowed);
        state["preview"] = json!(self.preview);
        state
    }
    pub(super) fn tick(&mut self) -> Result<Effects> {
        self.lock.refresh();
        let current_lock = self.lock.facts();
        let lock_changed = current_lock != self.signaled_lock;
        if lock_changed {
            self.signaled_lock = current_lock;
        }
        let mut effects = self.core.tick()?;
        let mut changed = lock_changed;
        let focus = self.core.focus.state();
        if focus != self.focus_published {
            self.focus_published = focus;
            self.core.dnd = self.core.focus.active();
            for row in &mut self.core.rows {
                if !self.core.focus.allows(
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
            changed = true;
        }
        if monotonic() - self.preferences_checked >= 1.0 {
            self.preferences_checked = monotonic();
            changed |= self.refresh_preferences();
        }
        changed |= std::mem::take(&mut self.preferences_dirty);
        if changed {
            effects.changed = true;
        }
        Ok(effects)
    }
    fn update_policies(&mut self, settings: &Value) -> bool {
        let mut changed = false;
        if let Ok(next) = policies(&settings) {
            if next != self.core.policies {
                self.core.policies = next;
                for row in &mut self.core.rows {
                    let app = if row.desktop.is_empty() {
                        &row.app
                    } else {
                        &row.desktop
                    };
                    if self
                        .core
                        .policies
                        .get(app)
                        .map(String::as_str)
                        .unwrap_or("banners")
                        != "banners"
                    {
                        row.banner = false;
                    }
                }
                changed = true;
            }
        }
        changed
    }
}
