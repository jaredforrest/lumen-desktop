use super::{
    BUS, Connection, Effects, HashMap, Header, Notifications, Notify, OwnedValue, PATH, UI, error,
    inline_image, interface, sender,
};
fn hint_string(hints: &HashMap<String, OwnedValue>, key: &str) -> String {
    hints
        .get(key)
        .and_then(|value| <&str>::try_from(value).ok())
        .unwrap_or("")
        .to_owned()
}
fn hint_bool(hints: &HashMap<String, OwnedValue>, key: &str) -> bool {
    hints
        .get(key)
        .and_then(|value| bool::try_from(value).ok())
        .unwrap_or(false)
}
fn hint_urgency(hints: &HashMap<String, OwnedValue>) -> u8 {
    hints
        .get("urgency")
        .and_then(|value| u8::try_from(value).ok())
        .unwrap_or(1)
        .min(2)
}
pub(super) async fn emit(
    conn: &Connection,
    effects: Effects,
    state: Option<String>,
) -> zbus::Result<()> {
    // Clients may release their action handler as soon as the notification closes.
    // Deliver the selected action before telling them to retire the notification.
    for (id, action) in effects.invoked {
        conn.emit_signal(None::<&str>, PATH, BUS, "ActionInvoked", &(id, action))
            .await?;
    }
    for (id, reason) in effects.closed {
        conn.emit_signal(None::<&str>, PATH, BUS, "NotificationClosed", &(id, reason))
            .await?;
    }
    if effects.changed {
        conn.emit_signal(
            None::<&str>,
            PATH,
            UI,
            "Changed",
            &(state.unwrap_or_default(),),
        )
        .await?;
    }
    Ok(())
}
#[interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["body", "actions", "icon-static", "persistence"]
    }
    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("Lumen Desktop Notifications", "lumen-desktop", "1.0", "1.2")
    }
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) -> zbus::fdo::Result<u32> {
        let image = {
            let state = self.state.lock().await;
            inline_image(
                &hints,
                &state.core.directory,
                replaces_id.max(state.core.next_id),
            )
        };
        let image = image.unwrap_or_else(|| {
            let value = hint_string(&hints, "image-path");
            if value.is_empty() {
                hint_string(&hints, "image_path")
            } else {
                value
            }
        });
        let request = Notify {
            app: app_name,
            replaces_id,
            icon: app_icon,
            summary,
            body,
            actions,
            desktop: hint_string(&hints, "desktop-entry"),
            image,
            urgency: hint_urgency(&hints),
            resident: hint_bool(&hints, "resident"),
            transient: hint_bool(&hints, "transient"),
            expire_timeout,
            sender: sender(&header),
        };
        let (id, effects, snapshot) = {
            let mut state = self.state.lock().await;
            let (id, effects) = state.core.notify(request).map_err(error)?;
            let snapshot = if effects.changed {
                Some(state.snapshot().to_string())
            } else {
                None
            };
            (id, effects, snapshot)
        };
        emit(conn, effects, snapshot).await.map_err(error)?;
        Ok(id)
    }
    async fn close_notification(
        &self,
        id: u32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) -> zbus::fdo::Result<()> {
        let (effects, snapshot) = {
            let mut state = self.state.lock().await;
            let effects = state
                .core
                .close_notification(id, &sender(&header))
                .map_err(error)?;
            let snapshot = if effects.changed {
                Some(state.snapshot().to_string())
            } else {
                None
            };
            (effects, snapshot)
        };
        emit(conn, effects, snapshot).await.map_err(error)
    }
}
