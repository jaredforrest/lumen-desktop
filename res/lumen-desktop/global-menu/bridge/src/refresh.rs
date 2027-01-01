use super::{
    Connection, Duration, Instant, Layout, MENU, Registration, Result, Runtime,
    State, Value, clean, json,
};
impl State {
    pub(super) fn registration_for_token(&self, token: &str) -> Option<Registration> {
        let mut parts = token.split(':');
        parts.next()?;
        let id = parts.next()?.parse::<u32>().ok()?;
        let epoch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        self.registrations
            .get(&id)
            .filter(|reg| reg.epoch == epoch)
            .cloned()
    }
}
impl Runtime {
    async fn menu_layout(conn: &Connection, reg: &Registration) -> Result<(u32, Value)> {
        let proxy = zbus::Proxy::new(conn, reg.owner.as_str(), reg.path.as_str(), MENU)
            .await
            .map_err(|e| e.to_string())?;
        let response = tokio::time::timeout(
            Duration::from_secs(2),
            proxy.call::<_, _, (u32, Layout)>("GetLayout", &(0_i32, -1_i32, Vec::<String>::new())),
        )
        .await
        .map_err(|_| "Menu layout timed out")?
        .map_err(|e| e.to_string())?;
        clean(&response.1, 0, &mut 4096)
            .map(|menu| (response.0, menu))
            .ok_or("Invalid menu layout".into())
    }
    async fn refresh_held(&self, conn: &Connection, reg: Option<Registration>) -> bool {
        let Some(reg) = reg.filter(|reg| !reg.owner.is_empty()) else {
            return false;
        };
        if !Self::name_has_owner(conn, &reg.owner).await {
            return false;
        }
        let Ok((revision, menu)) = Self::menu_layout(conn, &reg).await else {
            return false;
        };
        let mut state = self.state.lock().await;
        state.snapshot["menu"] = menu;
        state.snapshot["revision"] = json!(revision);
        state.last_refresh = Instant::now();
        drop(state);
        self.publish().await;

        true
    }

    pub(super) async fn refresh(&self, conn: &Connection) -> Result<()> {
        let (window, item, token, output_name, window_context) = self.current(conn).await?;
        let (held, snapshot, reg) = {
            let state = self.state.lock().await;
            let reg = state.registration_for_token(&state.held_token);
            (state.held_token.clone(), state.snapshot.clone(), reg)
        };
        if window.is_none() && !held.is_empty() && snapshot["token"] == held {
            if self.refresh_held(conn, reg).await {
                return Ok(());
            }
            self.state.lock().await.held_token.clear();
        }
        let mut menu = None;
        let mut revision = None;
        let mut error = String::new();
        if let Some(reg) = &item {
            match Self::menu_layout(conn, reg).await {
                Ok((number, value)) => {
                    revision = Some(number);
                    menu = Some(value)
                }
                Err(reason) => error = reason,
            }
        }
        let mut state = self.state.lock().await;
        if window.is_some() && token != state.held_token {
            state.held_token.clear();
        }
        state.output_name = output_name.clone();
        let title = window
            .as_ref()
            .and_then(|win| win["name"].as_str())
            .unwrap_or("");
        let app = window
            .as_ref()
            .map(|win| {
                win["app_id"]
                    .as_str()
                    .or_else(|| win["window_properties"]["class"].as_str())
                    .unwrap_or("Application")
            })
            .unwrap_or("Desktop");
        let context_app = window_context.as_ref().and_then(|(hint, _)| hint.clone());
        let context_window = window_context.as_ref().map(|(_, id)| *id);
        state.snapshot = json!({"token":token,"title":title,"supported":menu.is_some(),"menu":menu,"revision":revision,
                "error":error,
            "windowId":window.as_ref().map(|win|win["id"].clone()).unwrap_or(json!(0)),"outputName":output_name,
            "contextAppName":context_app,"contextWindowId":context_window,"mainWindowId":null,"appName":app});
        state.last_refresh = Instant::now();
        drop(state);
        self.publish().await;
        Ok(())
    }
}

#[test]
fn held_tokens_must_match_a_registered_window_and_epoch() {
    let mut state = State::new();
    state.registrations.insert(
        23,
        Registration {
            owner: ":1.21".into(),
            path: "/Menu".try_into().unwrap(),
            epoch: 3,
        },
    );
    assert!(state.registration_for_token("77:23:3").is_some());
    for token in ["77:24:3", "77:23:2", "77:23", "77:23:3:", "77:23:none", ""] {
        assert!(state.registration_for_token(token).is_none());
    }
}
