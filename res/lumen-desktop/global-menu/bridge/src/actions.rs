use super::{
    Connection, Duration, Instant, MENU, OwnedValue, Registration, Result, Runtime, Value,
    actionable,
};
impl Runtime {
    async fn guarded(
        &self,
        conn: &Connection,
        token: &str,
        read_only: bool,
    ) -> Result<Registration> {
        let (window, item, current, _, _) = self.current(conn).await?;
        let state = self.state.lock().await;
        if read_only
            && window.is_none()
            && !token.is_empty()
            && token == state.held_token
            && state.snapshot["token"] == token
        {
            if let Some(reg) = state.registration_for_token(token) {
                drop(state);
                if Self::name_has_owner(conn, &reg.owner).await {
                    return Ok(reg);
                }
                return Err("Exporter disconnected".into());
            }
        }
        if token.is_empty() || token != current || state.snapshot["token"] != token {
            return Err("Stale or unfocused menu".into());
        }
        drop(state);
        let item = item.ok_or("Stale or unfocused menu")?;
        if !Self::name_has_owner(conn, &item.owner).await {
            return Err("Exporter disconnected".into());
        }
        Ok(item)
    }
    pub(super) async fn open(&self, conn: &Connection, token: &str, id: i32) -> bool {
        let Ok(reg) = self.guarded(conn, token, true).await else {
            return false;
        };
        let node = {
            let state = self.state.lock().await;
            actionable(&state.snapshot["menu"], id).cloned()
        };
        let Some(node) = node else {
            return false;
        };
        if node["enabled"] != true || node["visible"] != true || node["submenu"] != true {
            return false;
        }
        let Ok(proxy) = zbus::Proxy::new(conn, reg.owner.as_str(), reg.path.as_str(), MENU).await
        else {
            return false;
        };
        if !matches!(
            tokio::time::timeout(
                Duration::from_secs(2),
                proxy.call::<_, _, bool>("AboutToShow", &(id,))
            )
            .await,
            Ok(Ok(_))
        ) {
            return false;
        }
        let _ = self.refresh(conn).await;
        true
    }
    pub(super) async fn activate(
        &self,
        conn: &Connection,
        token: &str,
        id: i32,
        revision: Option<u32>,
    ) -> bool {
        if self.guarded(conn, token, false).await.is_err() {
            return false;
        }
        if self.refresh(conn).await.is_err() {
            return false;
        }
        let Ok(reg) = self.guarded(conn, token, false).await else {
            return false;
        };
        let node = {
            let state = self.state.lock().await;
            if revision.is_some_and(|revision| {
                state.snapshot["revision"].as_u64() != Some(revision as u64)
            }) {
                return false;
            }
            actionable(&state.snapshot["menu"], id).cloned()
        };
        let Some(node) = node else {
            return false;
        };
        if node["enabled"] != true
            || node["visible"] != true
            || node["submenu"] == true
            || node["separator"] == true
        {
            return false;
        }
        let Ok(proxy) = zbus::Proxy::new(conn, reg.owner.as_str(), reg.path.as_str(), MENU).await
        else {
            return false;
        };
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            proxy.call::<_, _, ()>("Event", &(id, "clicked", OwnedValue::from(0_i32), 0_u32)),
        )
        .await;
        if !matches!(result, Ok(Ok(()))) {
            return false;
        }
        self.state.lock().await.last_refresh = Instant::now() - Duration::from_secs(5);
        true
    }
    async fn activate_when_focused(
        &self,
        conn: Connection,
        token: String,
        id: i32,
        revision: Option<u32>,
    ) {
        let generation = {
            let mut state = self.state.lock().await;
            state.pending_action += 1;
            state.pending_action
        };
        let runtime = self.clone();
        tokio::spawn(async move {
            let deadline = Instant::now() + Duration::from_millis(500);
            loop {
                if runtime.state.lock().await.pending_action != generation {
                    return;
                }
                match runtime.current(&conn).await {
                    Ok((Some(_), _, current, _, _)) => {
                        if current == token {
                            let _ = runtime.refresh(&conn).await;
                            let _ = runtime.activate(&conn, &token, id, revision).await;
                        }
                        return;
                    }
                    Err(_) => return,
                    _ => {}
                }
                if Instant::now() >= deadline {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(16)).await;
            }
        });
    }
    pub(super) async fn input(&self, conn: &Connection, data: Value) {
        let action = data["action"].as_str().unwrap_or("");
        let token = data["token"].as_str().unwrap_or("");
        let id = data["id"]
            .as_i64()
            .and_then(|id| i32::try_from(id).ok())
            .unwrap_or(0);
        match action {
            "hold" => {
                let mut state = self.state.lock().await;
                state.pending_action += 1;
                if state.snapshot["token"] == token {
                    state.held_token = token.into();
                }
            }
            "release" => {
                self.state.lock().await.held_token.clear();
                self.queue_refresh();
            }
            "open" => {
                let _ = self.open(conn, token, id).await;
            }
            "activate" => {
                let _ = self.activate(conn, token, id, None).await;
            }
            "activate_when_focused" => {
                let revision = if data["revision"].is_null() {
                    None
                } else {
                    match data["revision"]
                        .as_u64()
                        .and_then(|value| u32::try_from(value).ok())
                    {
                        Some(value) => Some(value),
                        None => return,
                    }
                };
                self.activate_when_focused(conn.clone(), token.into(), id, revision)
                    .await
            }
            _ => eprintln!("Invalid menu action"),
        }
    }
}
