use super::{
    HashSet, MAX_APP_IDS, MAX_PROCESSES, MetadataExt, ObservationStore, OpenOptions,
    OpenOptionsExt, Read, Recovery, Result, Value, mru, valid_app_id, valid_identity, windows,
};
impl ObservationStore {
    pub fn load(&mut self) -> Vec<Value> {
        self.load_state().processes
    }
    pub fn load_state(&mut self) -> Recovery {
        match self.read() {
            Ok(value) => value,
            Err(error) => {
                if error != "missing" {
                    self.warning = "Previous application observations were not restored.".into();
                }
                Recovery {
                    processes: Vec::new(),
                    history: mru::History::default(),
                    windows: windows::History::default(),
                }
            }
        }
    }
    fn read(&self) -> Result<Recovery> {
        let data = self.read_data()?;
        let version = data["version"]
            .as_u64()
            .filter(|v| matches!(v, 1..=3))
            .ok_or("Unsupported recovery record")?;
        let obj = data
            .as_object()
            .filter(|obj| {
                obj.len() == (version as usize + 3)
                    && ["version", "epoch", "bootId", "processes"]
                        .iter()
                        .all(|key| obj.contains_key(*key))
                    && (version == 1 || obj.contains_key("activationHistory"))
                    && (version < 3 || obj.contains_key("windowHistory"))
            })
            .ok_or("Invalid recovery record")?;
        if obj["epoch"] != self.epoch || obj["bootId"] != self.boot_id {
            return Err("Recovery scope changed".into());
        }
        Self::restore(&data, version)
    }
    fn restore(obj: &Value, version: u64) -> Result<Recovery> {
        let rows = obj["processes"]
            .as_array()
            .filter(|rows| rows.len() <= MAX_PROCESSES)
            .ok_or("Invalid recovery process list")?;
        validate(rows)?;
        let history = if version >= 2 {
            mru::History::from_saved(&obj["activationHistory"], rows)?
        } else {
            mru::History::default()
        };
        let windows = if version == 3 {
            windows::History::from_saved(&obj["windowHistory"], rows)?
        } else {
            windows::History::default()
        };
        Ok(Recovery {
            processes: rows.clone(),
            history,
            windows,
        })
    }
    fn read_data(&self) -> Result<Value> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.path())
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    "missing".into()
                } else {
                    error.to_string()
                }
            })?;
        let info = file.metadata().map_err(|error| error.to_string())?;
        if !info.is_file()
            // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
            || info.uid() != unsafe { libc::getuid() }
            || info.mode() & 0o077 != 0
            || info.nlink() != 1
            || info.len() > 1024 * 1024
        {
            return Err("Invalid recovery record".into());
        }
        let mut bytes = Vec::new();
        file.take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() > 1024 * 1024 {
            return Err("Recovery record exceeds limit".into());
        }
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid recovery record")?;
        Ok(data)
    }
}
fn validate(rows: &[Value]) -> Result<()> {
    let mut pids = HashSet::new();
    for row in rows {
        let obj = row
            .as_object()
            .filter(|obj| {
                obj.len() == 2 && obj.contains_key("identity") && obj.contains_key("apps")
            })
            .ok_or("Invalid recovery identity")?;
        if !valid_identity(&obj["identity"])
            || !obj["identity"]["pid"]
                .as_u64()
                .is_some_and(|pid| pids.insert(pid))
        {
            return Err("Invalid recovery identity".into());
        }
        let apps = obj["apps"]
            .as_array()
            .filter(|apps| !apps.is_empty() && apps.len() <= MAX_APP_IDS)
            .ok_or("Invalid recovered advertisement")?;
        let mut seen = HashSet::new();
        if !apps.iter().all(|value| {
            value
                .as_str()
                .is_some_and(|app| valid_app_id(app) && seen.insert(app))
        }) {
            return Err("Invalid recovered advertisement".into());
        }
    }
    Ok(())
}
