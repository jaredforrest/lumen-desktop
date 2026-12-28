use super::*;

fn wire_property(key: &str, value: &Json) -> AppResult<OwnedValue> {
    Ok(match key {
        "Metadata" => owned(metadata(value)?)?,
        "Position" => OwnedValue::from(value.as_i64().ok_or("Integer property missing")?),
        "Volume" | "Rate" | "MinimumRate" | "MaximumRate" => {
            OwnedValue::from(value.as_f64().ok_or("Floating property missing")?)
        }
        "CanGoNext" | "CanGoPrevious" | "CanPlay" | "CanPause" | "CanSeek" | "CanControl" => {
            OwnedValue::from(value.as_bool().ok_or("Boolean property missing")?)
        }
        _ => owned(value.as_str().ok_or("String property missing")?.to_owned())?,
    })
}
#[interface(name = "org.lumen.MediaFixture")]
impl Control {
    async fn add(&self, value: &str) -> zbus::fdo::Result<()> {
        let config: Json = serde_json::from_str(value).map_err(failed)?;
        let short = config["name"]
            .as_str()
            .ok_or_else(|| failed("Player name missing"))?;
        let name = format!("{ROOT}.{short}");
        let generation = {
            let mut state = self.state.lock().unwrap();
            if state.players.contains_key(short) {
                return Err(failed("Duplicate player"));
            }
            state.next_generation += 1;
            state.next_generation
        };
        let data = Arc::new(PlayerData {
            name: name.clone(),
            generation,
            identity: config["identity"].as_str().unwrap_or(short).to_owned(),
            identity_held: AtomicBool::new(config["holdIdentity"].as_bool().unwrap_or(false)),
            identity_ready: tokio::sync::Notify::new(),
            properties: Mutex::new(default_properties()),
            recorder: self.recorder.clone(),
        });
        if let Some(properties) = config["properties"].as_object() {
            data.configure(properties);
        }
        let connection = zbus::connection::Builder::session()
            .map_err(failed)?
            .name(name.as_str())
            .map_err(failed)?
            .serve_at(PATH, Root(data.clone()))
            .map_err(failed)?
            .serve_at(PATH, Player(data.clone()))
            .map_err(failed)?
            .build()
            .await
            .map_err(failed)?;
        self.state
            .lock()
            .unwrap()
            .players
            .insert(short.to_owned(), Entry { data, connection });
        Ok(())
    }
    fn release_identity(&self, key: &str) -> zbus::fdo::Result<()> {
        let state = self.state.lock().unwrap();
        let entry = state
            .players
            .get(key)
            .ok_or_else(|| failed("Player missing"))?;
        entry.data.identity_held.store(false, Ordering::Release);
        entry.data.identity_ready.notify_waiters();
        Ok(())
    }
    async fn remove(&self, key: &str) -> zbus::fdo::Result<()> {
        let entry = self
            .state
            .lock()
            .unwrap()
            .players
            .remove(key)
            .ok_or_else(|| failed("Player missing"))?;
        entry
            .connection
            .release_name(entry.data.name.as_str())
            .await
            .map_err(failed)?;
        Ok(())
    }
    async fn configure(&self, key: &str, value: &str) -> zbus::fdo::Result<()> {
        let values: Json = serde_json::from_str(value).map_err(failed)?;
        let values = values
            .as_object()
            .ok_or_else(|| failed("Properties must be an object"))?;
        let (data, connection) = {
            let state = self.state.lock().unwrap();
            let entry = state
                .players
                .get(key)
                .ok_or_else(|| failed("Player missing"))?;
            (entry.data.clone(), entry.connection.clone())
        };
        data.configure(values);
        let mut changed = HashMap::new();
        let mut invalidated = Vec::new();
        for (key, value) in values {
            if value.is_null() {
                invalidated.push(key.clone());
            } else {
                changed.insert(key.clone(), wire_property(key, value).map_err(failed)?);
            }
        }
        connection
            .emit_signal(
                None::<&str>,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(PLAYER, changed, invalidated),
            )
            .await
            .map_err(failed)?;
        Ok(())
    }
    fn calls(&self) -> String {
        serde_json::to_string(&*self.recorder.calls.lock().unwrap()).unwrap()
    }
}
