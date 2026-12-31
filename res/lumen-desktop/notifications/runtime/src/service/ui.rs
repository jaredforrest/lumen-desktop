use super::{
    Connection, Header, Result, Ui, Value, authority, boot_time_ms, emit, error,
    interface, json, policies, previews_allowed, read_settings, sender, set_settings,
};
#[interface(name = "org.lumendesktop.Notifications")]
impl Ui {
    async fn probe(&self) -> String {
        let state = self.state.lock().await;
        json!({"instance":state.instance,"commandUntil":boot_time_ms()+1000}).to_string()
    }
    async fn snapshot(&self) -> String {
        self.state.lock().await.snapshot().to_string()
    }
    async fn command(
        &self,
        encoded: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) -> zbus::fdo::Result<()> {
        let data: Value = serde_json::from_str(&encoded).map_err(error)?;
        {
            let state = self.state.lock().await;
            authority(&data, &state.instance).map_err(error)?;
        }
        if data["action"] == "policy" {
            return self.policy(&data, conn);
        }
        let alive = if data["action"] == "invoke" {
            let owner = {
                let mut state = self.state.lock().await;
                let facts = state.lock.snapshot();
                if !previews_allowed(&state.preview, &facts, state.host_locked) {
                    return Ok(());
                }
                state
                    .core
                    .rows
                    .iter()
                    .find(|row| Some(row.id as u64) == data["id"].as_u64())
                    .map(|row| row.sender.clone())
            };
            alive(conn, owner).await?
        } else {
            false
        };
        let (effects, snapshot) = {
            let mut state = self.state.lock().await;
            let effects = state
                .core
                .command(&data, &sender(&header), |_| alive)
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
impl Ui {
    fn policy(&self, data: &Value, conn: &Connection) -> zbus::fdo::Result<()> {
        let app = data["app"]
            .as_str()
            .ok_or_else(|| error("Invalid notification policy"))?
            .to_owned();
        let policy = data["policy"]
            .as_str()
            .ok_or_else(|| error("Invalid notification policy"))?
            .to_owned();
        if app.is_empty()
            || app.chars().count() > 255
            || !["banners", "silent", "off"].contains(&policy.as_str())
        {
            return Err(error("Invalid notification policy"));
        }
        let service = self.state.clone();
        let conn = conn.clone();
        let applied_app = app.clone();
        let applied_policy = policy.clone();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(move || -> Result<Value> {
                let mut settings = read_settings()?;
                settings["notifications"]["policies"][&app] = json!(policy);
                set_settings(settings["notifications"].clone())
            })
            .await;
            match result {
                Ok(Ok(settings)) => {
                    if let Ok(next) = policies(&settings) {
                        let (effects, snapshot) = {
                            let mut state = service.lock().await;
                            state.core.policies = next;
                            let effects = match state.core.set_policy(&applied_app, &applied_policy)
                            {
                                Ok(effects) => effects,
                                Err(error) => {
                                    eprintln!("Notification policy was not applied: {error}");
                                    return;
                                }
                            };
                            let snapshot = Some(state.snapshot().to_string());
                            (effects, snapshot)
                        };
                        let _ = emit(&conn, effects, snapshot).await;
                    }
                }
                other => eprintln!("Notification policy was not applied: {other:?}"),
            }
        });
        return Ok(());
    }
}
async fn alive(conn: &Connection, owner: Option<String>) -> zbus::fdo::Result<bool> {
    Ok(if let Some(owner) = owner {
        let bus = zbus::Proxy::new(
            conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .map_err(error)?;
        bus.call::<_, _, bool>("NameHasOwner", &(owner.as_str(),))
            .await
            .unwrap_or(false)
    } else {
        false
    })
}
