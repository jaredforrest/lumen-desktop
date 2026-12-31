use super::{
    Focus, HashSet, OpenOptions, OpenOptionsExt, PathBuf, Result, SystemTime, UNIX_EPOCH, Value,
    Write, boot_time, default_profiles, fs, json, profile, wall_time,
};
impl Focus {
    pub fn new(path: PathBuf) -> Result<Self> {
        let mut focus = Self {
            path,
            profiles: default_profiles(),
            manual: None,
            until: 0.0,
            boot_deadline: 0.0,
        };
        let raw = match fs::read(&focus.path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(focus),
            Err(error) => return Err(error.to_string()),
        };
        let result = focus.restore(&raw);
        if result.is_err() {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos();
            fs::rename(
                &focus.path,
                focus
                    .path
                    .with_file_name(format!("focus-invalid-{stamp}.json")),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(focus)
    }
    fn restore(&mut self, raw: &[u8]) -> Result<()> {
        let value: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        if value["version"] != 1 {
            return Err("Invalid Focus state".into());
        }
        let rows = value["profiles"]
            .as_array()
            .ok_or("Invalid Focus profiles")?;
        if !(1..=20).contains(&rows.len()) {
            return Err("Invalid Focus profiles".into());
        }
        let profiles = rows.iter().map(profile).collect::<Result<Vec<_>>>()?;
        let mut ids = HashSet::new();
        if profiles
            .iter()
            .any(|item| !ids.insert(item["id"].as_str().unwrap_or("")))
        {
            return Err("Invalid Focus profiles".into());
        }
        let manual = match value.get("manual") {
            Some(Value::Null) | None => None,
            Some(Value::String(text)) if text.is_empty() || ids.contains(text.as_str()) => {
                Some(text.clone())
            }
            _ => return Err("Invalid active Focus".into()),
        };
        let until = value.get("until").and_then(Value::as_f64).unwrap_or(0.0);
        if !until.is_finite() || until < 0.0 {
            return Err("Invalid Focus expiry".into());
        }
        self.profiles = profiles;
        self.manual = manual;
        self.until = until;
        if until > 0.0 {
            let remaining = (until - wall_time()).min(86400.0);
            if remaining <= 0.0 {
                self.manual = None;
                self.until = 0.0;
            } else {
                self.boot_deadline = boot_time() + remaining;
            }
        }
        Ok(())
    }
    pub fn save(&self) -> Result<()> {
        let pending = self.path.with_extension("tmp");
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&pending)
            .map_err(|e| e.to_string())?;
        file.write_all(
            json!({"version":1,"profiles":self.profiles,"manual":self.manual,"until":self.until})
                .to_string()
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(pending, &self.path).map_err(|e| e.to_string())
    }
}
