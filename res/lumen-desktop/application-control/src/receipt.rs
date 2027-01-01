use super::{
    Control, HashSet, LIFETIME, MAX_WINDOWS, MetadataExt, OpenOptions,
    OpenOptionsExt, Read, Result, Value, now,
};

impl Control {
    pub(super) fn read(&self, value: &str) -> Result<Value> {
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.receipt(value)?)
            .map_err(|error| error.to_string())?;
        let info = file.metadata().map_err(|error| error.to_string())?;
        if !info.is_file()
            // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
            || info.uid() != unsafe { libc::getuid() }
            || info.mode() & 0o077 != 0
            || info.len() > 131072
        {
            return Err("Invalid confirmation receipt".into());
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        let receipt: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid confirmation receipt")?;
        validate_receipt(receipt)
    }
}
fn validate_receipt(receipt: Value) -> Result<Value> {
    let obj = receipt
        .as_object()
        .filter(|obj| {
            obj.len() == 5
                && ["version", "created", "epoch", "windows", "processes"]
                    .iter()
                    .all(|key| obj.contains_key(*key))
        })
        .ok_or("Invalid confirmation receipt")?;
    if obj["version"].as_u64() != Some(1) {
        return Err("Invalid confirmation receipt".into());
    }
    check_freshness(obj)?;
    let windows = obj["windows"]
        .as_array()
        .filter(|rows| !rows.is_empty() && rows.len() <= MAX_WINDOWS)
        .ok_or("Invalid confirmation processes")?;
    let processes = obj["processes"]
        .as_array()
        .filter(|rows| !rows.is_empty() && rows.len() <= MAX_WINDOWS)
        .ok_or("Invalid confirmation processes")?;

    let window_pids = check_windows(windows)?;
    let process_pids = check_processes(processes)?;
    if window_pids != process_pids {
        return Err("Confirmation process membership is inconsistent".into());
    }
    Ok(receipt)
}

fn check_windows(windows: &[Value]) -> Result<HashSet<u64>> {
    let mut ids = HashSet::new();
    let mut window_pids = HashSet::new();
    for window in windows {
        let row = window
            .as_object()
            .filter(|row| {
                row.len() == 3
                    && ["id", "pid", "app_id"]
                        .iter()
                        .all(|key| row.contains_key(*key))
            })
            .ok_or("Invalid confirmation window")?;
        let id = row["id"]
            .as_u64()
            .filter(|value| *value > 0)
            .ok_or("Invalid confirmation window")?;
        let pid = row["pid"]
            .as_u64()
            .filter(|value| *value > 0)
            .ok_or("Invalid confirmation window")?;
        let app = row["app_id"]
            .as_str()
            .filter(|value| !value.is_empty() && value.len() <= 256 && *value != "org.quickshell")
            .ok_or("Invalid confirmation window")?;
        if app.is_empty() || !ids.insert(id) {
            return Err("Invalid confirmation window".into());
        }
        window_pids.insert(pid);
    }
    Ok(window_pids)
}
fn check_processes(processes: &[Value]) -> Result<HashSet<u64>> {
    let mut process_pids = HashSet::new();
    for process in processes {
        let row = process
            .as_object()
            .filter(|row| {
                row.len() == 4
                    && ["pid", "start", "device", "inode"]
                        .iter()
                        .all(|key| row.contains_key(*key))
            })
            .ok_or("Invalid confirmation process")?;
        let pid = row["pid"]
            .as_u64()
            .filter(|pid| *pid >= 2)
            .ok_or("Invalid confirmation process")?;
        for key in ["start", "device", "inode"] {
            row[key].as_u64().ok_or("Invalid confirmation process")?;
        }
        if !process_pids.insert(pid) {
            return Err("Invalid confirmation process".into());
        }
    }
    Ok(process_pids)
}

fn check_freshness(obj: &serde_json::Map<String, Value>) -> Result<()> {
    let created = obj["created"]
        .as_f64()
        .ok_or("Invalid confirmation time or session")?;
    let age = now() - created;
    if !age.is_finite() || age < 0.0 || age >= LIFETIME {
        return Err("Confirmation expired; select the application again".into());
    }
    if !obj["epoch"]
        .as_str()
        .is_some_and(|epoch| !epoch.is_empty() && epoch.len() <= 256)
    {
        return Err("Invalid confirmation time or session".into());
    }
    Ok(())
}
