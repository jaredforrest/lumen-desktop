use super::{History, Result, Value, atomic, fs, json, random_id, read_json};
impl History {
    pub fn enabled(&self) -> bool {
        let Some(value) = read_json(&self.consent, 1024).ok().flatten() else {
            return false;
        };
        value.as_object().is_some_and(|object| {
            object.len() == 2 && object["version"].as_u64() == Some(1) && object["enabled"] == true
        })
    }

    pub fn advance_barrier(&self) -> Result<()> {
        atomic(
            &self.runtime.join("clear-state.json"),
            &json!({"time":(self.now)(),"epoch":random_id()?}),
        )
    }

    pub fn barrier(&self) -> Result<Value> {
        let Some(value) = read_json(&self.runtime.join("clear-state.json"), 128)? else {
            return Ok(json!({"time":0,"epoch":""}));
        };
        let object = value
            .as_object()
            .filter(|object| {
                object.len() == 2 && object.contains_key("time") && object.contains_key("epoch")
            })
            .ok_or("Invalid clear barrier")?;
        let time = object["time"]
            .as_f64()
            .filter(|time| time.is_finite() && *time >= 0.0)
            .ok_or("Invalid clear barrier")?;
        let epoch = object["epoch"].as_str().ok_or("Invalid clear barrier")?;
        if !time.is_finite()
            || epoch.len() != 32
            || !epoch
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err("Invalid clear barrier".into());
        }
        Ok(value)
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<Value> {
        self.locked(|| {
            if enabled {
                if !self.enabled() {
                    self.advance_barrier()?;
                }
                atomic(&self.consent, &json!({"version":1,"enabled":true}))?;
            } else {
                self.advance_barrier()?;
                match fs::remove_file(&self.consent) {
                    Ok(()) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(error.to_string()),
                }
                atomic(&self.data, &json!([]))?;
            }
            Ok(())
        })?;
        self.status()
    }
}
