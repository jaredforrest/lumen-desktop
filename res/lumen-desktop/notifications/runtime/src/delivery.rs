use super::{
    Action, Core, Effects, LIMIT, Notify, Result, Row, local_image, monotonic, notification_app,
    notification_icon, notification_summary, timestamp_ms, timestamp_ns,
};
impl Core {
    fn identifier(&mut self, request: &Notify) -> u32 {
        let existing = if request.replaces_id > 0 {
            self.rows.iter().position(|row| {
                row.id == request.replaces_id && row.active && row.sender == request.sender
            })
        } else {
            None
        };
        let id = if let Some(index) = existing {
            self.rows.remove(index).id
        } else {
            let mut candidate = self.next_id;
            while self.rows.iter().any(|row| row.id == candidate) {
                candidate = if candidate == u32::MAX {
                    1
                } else {
                    candidate + 1
                };
            }
            self.next_id = if candidate == u32::MAX {
                1
            } else {
                candidate + 1
            };
            candidate
        };
        id
    }
    fn build_row(&self, request: Notify, id: u32) -> Result<(Row, String)> {
        let (now, banner_duration, deadline) = timing(&request);
        let app = request.app.chars().take(256).collect::<String>();
        let desktop = request.desktop.chars().take(256).collect::<String>();
        let legacy_app = if app.is_empty() {
            if desktop.is_empty() {
                "Notification".into()
            } else {
                desktop.clone()
            }
        } else {
            app.clone()
        };
        let app = notification_app(&app, &desktop);
        let actions = request
            .actions
            .chunks_exact(2)
            .take(16)
            .map(|pair| Action {
                id: pair[0].chars().take(256).collect(),
                label: pair[1].chars().take(256).collect(),
            })
            .collect();
        let allowed = self.focus.allows(
            if desktop.is_empty() {
                &legacy_app
            } else {
                &desktop
            },
            request.urgency,
        );
        let row = Row {
            id,
            app,
            desktop,
            summary: notification_summary(&request.summary.chars().take(1024).collect::<String>()),
            body: request.body.chars().take(8192).collect(),
            icon: notification_icon(&request.icon.chars().take(2048).collect::<String>()),
            image: local_image(&request.image),
            actions,
            urgency: request.urgency.min(2),
            resident: request.resident,
            transient: request.transient,
            timestamp: timestamp_ms()?,
            active: true,
            sender: request.sender,
            unread: true,
            banner: allowed,
            delivery: timestamp_ns()?.to_string(),
            deadline,
            banner_deadline: if banner_duration > 0. {
                now + banner_duration
            } else {
                0.
            },
            held: None,
            held_by: None,
        };
        Ok((row, legacy_app))
    }
    pub fn notify(&mut self, request: Notify) -> Result<(u32, Effects)> {
        let mut effects = Effects::default();
        let id = self.identifier(&request);
        let (row, legacy_app) = self.build_row(request, id)?;
        let group = if row.desktop.is_empty() {
            &row.app
        } else {
            &row.desktop
        };
        // A readable fallback must not bypass an existing sender's delivery policy.
        let legacy_group = if row.desktop.is_empty() {
            &legacy_app
        } else {
            &row.desktop
        };
        let policy = self
            .policies
            .get(group)
            .or_else(|| self.policies.get(legacy_group))
            .map(String::as_str)
            .unwrap_or("banners");
        if policy == "off" {
            effects.closed.push((id, 2));
            effects.changed = true;
            self.save()?;
            return Ok((id, effects));
        }
        let mut row = row;
        if policy != "banners" {
            row.banner = false;
        }
        self.rows.insert(0, row);
        while self.rows.len() > LIMIT {
            self.close_index(LIMIT, 2, false, &mut effects);
        }
        let mut banners = 0;
        for row in &mut self.rows {
            if row.banner {
                banners += 1;
                if banners > 3 {
                    row.banner = false;
                }
            }
        }
        effects.changed = true;
        self.save()?;
        Ok((id, effects))
    }
}
fn timing(request: &Notify) -> (f64, f64, f64) {
    let now = monotonic();
    let duration = request.expire_timeout;
    let banner_duration = if duration == 0 || request.urgency == 2 {
        0.
    } else if duration > 0 {
        duration as f64 / 1000.
    } else {
        7.
    };
    let deadline = if duration > 0 {
        now + duration as f64 / 1000.
    } else if request.transient && duration < 0 {
        now + 7.
    } else {
        0.
    };
    (now, banner_duration, deadline)
}
