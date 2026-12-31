use super::{History, MAX_BYTES, Result, Value, atomic, json, random_id};
impl History {
    pub fn ingest(
        &self,
        text: Option<&str>,
        sensitive: bool,
        captured_at: Option<f64>,
        epoch: Option<&str>,
    ) -> Result<Value> {
        self.locked(|| {
            let now = (self.now)();
            let barrier = self.barrier()?;
            if epoch.is_some_and(|epoch| Some(epoch) != barrier["epoch"].as_str()) {
                return Ok(json!({"recorded":false}));
            }
            if captured_at.is_some_and(|at| {
                !at.is_finite()
                    || at < barrier["time"].as_f64().unwrap_or(0.0)
                    || now - at < 0.0
                    || now - at >= self.retention as f64
            }) {
                return Ok(json!({"recorded":false}));
            }
            let Some(text) = text
                .filter(|text| !text.is_empty() && text.len() <= MAX_BYTES && !text.contains('\0'))
            else {
                return Ok(json!({"recorded":false}));
            };
            if !self.enabled() || sensitive {
                return Ok(json!({"recorded":false}));
            }
            let mut items = self.entries(false)?;
            if items.first().is_some_and(|item| item["text"] == text) {
                return Ok(json!({"recorded":false}));
            }
            items.insert(
                0,
                json!({"id":random_id()?,"text":text,"timestamp":(self.wall)(),
                        "created_monotonic":captured_at.unwrap_or(now)}),
            );
            items.truncate(self.limit);
            atomic(&self.data, &json!(items))?;
            Ok(json!({"recorded":true}))
        })
    }

    pub fn list(&self, query: &str) -> Result<Value> {
        self.locked(|| {
            if !self.enabled() {
                return self.status();
            }
            let items = self.entries(false)?;
            atomic(&self.data, &json!(items))?;
            let folded = query.to_lowercase();
            let entries = items
                .iter()
                .filter_map(|item| {
                    let text = item["text"].as_str()?;
                    if !text.to_lowercase().contains(&folded) {
                        return None;
                    }
                    Some(
                        json!({"id":item["id"],"text":text.chars().take(4096).collect::<String>(),
                            "timestamp":item["timestamp"],"truncated":text.chars().count()>4096}),
                    )
                })
                .collect::<Vec<_>>();
            let mut state = self.status()?;
            state["entries"] = json!(entries);
            Ok(state)
        })
    }

    pub fn clear(&self) -> Result<Value> {
        self.locked(|| {
            self.advance_barrier()?;
            atomic(&self.data, &json!([]))
        })?;
        self.status()
    }

    pub fn copy(&self, id: &str, mut writer: impl FnMut(&str) -> Result<()>) -> Result<Value> {
        self.locked(|| {
            if !self.enabled() {
                return Err("Clipboard history is disabled".into());
            }
            let items = self.entries(false)?;
            let row = items
                .iter()
                .find(|row| row["id"] == id)
                .ok_or("Clipboard item expired or was cleared")?;
            writer(row["text"].as_str().ok_or("Invalid history text")?)?;
            let mut state = self.status()?;
            state["copied"] = json!(true);
            Ok(state)
        })
    }
}
