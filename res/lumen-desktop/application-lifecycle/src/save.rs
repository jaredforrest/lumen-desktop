use super::{
    ObservationStore, OpenOptions, OpenOptionsExt, Result,
    Value, Write, fs, json, mru, windows,
};
impl ObservationStore {
    pub fn save(&mut self, rows: &[Value]) -> Result<()> {
        self.save_state(rows, &mru::History::default())
    }
    pub fn save_state(&mut self, rows: &[Value], history: &mru::History) -> Result<()> {
        self.save_complete(rows, history, &windows::History::default())
    }
    pub fn save_complete(
        &mut self,
        rows: &[Value],
        history: &mru::History,
        windows: &windows::History,
    ) -> Result<()> {
        let history = mru::History::from_saved(&history.value(), rows)?.value();
        let windows = windows::History::from_saved(&windows.value(), rows)?.value();
        let mut data = json!({"version":3,"epoch":self.epoch,"bootId":self.boot_id,"processes":rows,
                "activationHistory":[],"windowHistory":[]});
        let base = serde_json::to_vec(&data)
            .map_err(|error| error.to_string())?
            .len();
        let mut used = base;
        data["activationHistory"] = bounded(&history, &mut used, "Invalid application order")?;
        data["windowHistory"] = bounded(&windows, &mut used, "Invalid native window order")?;
        let encoded = serde_json::to_vec(&data).map_err(|error| error.to_string())?;
        if self.previous.as_ref() == Some(&encoded) {
            return Ok(());
        }
        if encoded.len() > 1024 * 1024 {
            return Err("Recovery record exceeds limit".into());
        }
        self.publish(encoded)
    }
    fn publish(&mut self, encoded: Vec<u8>) -> Result<()> {
        let random = fs::read_to_string("/proc/sys/kernel/random/uuid")
            .map_err(|error| error.to_string())?
            .trim()
            .replace('-', "");
        let temporary = self
            .directory
            .join(format!(".{}.json.{random}", self.epoch));
        let result = (|| -> Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&temporary)
                .map_err(|error| error.to_string())?;
            file.write_all(&encoded)
                .map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
            fs::rename(&temporary, self.path()).map_err(|error| error.to_string())?;
            self.sync_directory()?;
            self.previous = Some(encoded);
            Ok(())
        })();
        let _ = fs::remove_file(&temporary);
        result
    }
}
fn bounded(value: &Value, used: &mut usize, message: &str) -> Result<Value> {
    let mut retained = Vec::new();
    for row in value.as_array().ok_or(message)? {
        let size = serde_json::to_vec(row)
            .map_err(|error| error.to_string())?
            .len()
            + usize::from(!retained.is_empty());
        if *used + size > 1024 * 1024 {
            break;
        }
        *used += size;
        retained.push(row.clone());
    }
    Ok(Value::Array(retained))
}
