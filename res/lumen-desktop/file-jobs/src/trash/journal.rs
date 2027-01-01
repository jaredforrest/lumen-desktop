use super::{
    AsRawFd, AtomicBool, Facts, File, HashMap, Inner, JobResult, MAX_JOURNAL_BYTES, Mutex, OsStr,
    PathBuf, Read, Trash, Value, Write, directory, fs, identity, json, name, open_at, stat_fd,
    token, trash_root,
};
impl Trash {
    pub fn new() -> JobResult<Self> {
        Self::new_at(trash_root()?)
    }

    pub(super) fn new_at(root: PathBuf) -> JobResult<Self> {
        if !root.is_absolute() {
            return Err("Personal Trash must be an absolute location".into());
        }
        let root_identity = match directory(libc::AT_FDCWD, root.as_os_str(), true) {
            Ok(root) => Some(identity(&root)?),
            Err(_)
                if fs::symlink_metadata(&root)
                    .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
            {
                None
            }
            Err(error) => return Err(error),
        };
        let engine = Self {
            root,
            inner: Mutex::new(Inner {
                root_identity,
                recovery_identity: None,
                pending: HashMap::new(),
                history: Vec::new(),
                active: None,
            }),
            stop: AtomicBool::new(false),
            worker: Mutex::new(None),
            #[cfg(test)]
            after_stage: Mutex::new(None),
        };
        engine.restore_history()?;
        Ok(engine)
    }

    fn restore_history(&self) -> JobResult<()> {
        let mut inner = self.state()?;
        if inner.root_identity.is_none() {
            return Ok(());
        }
        let root = directory(libc::AT_FDCWD, self.root.as_os_str(), true)?;
        if fs::symlink_metadata(self.root.join(".lumen-deletion")).is_ok() {
            let recovery = self.recovery(&mut inner, &root, false)?;
            if fs::symlink_metadata(self.root.join(".lumen-deletion/journal.json")).is_ok() {
                inner.history = load_operations(&recovery)?;
            }
        }
        Ok(())
    }
    pub(super) fn persist(&self, inner: &mut Inner) -> JobResult<()> {
        let raw = encode_history(&inner.history)?;
        let root = directory(libc::AT_FDCWD, self.root.as_os_str(), true)?;
        let recovery = self.recovery(inner, &root, true)?;
        self.validate_journal(&recovery)?;
        let temporary = format!(".journal.{}", token()?[..16].to_owned());
        let mut output = open_at(
            recovery.as_raw_fd(),
            OsStr::new(&temporary),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW,
            0o600,
        )?;
        let result = (|| -> JobResult<()> {
            output.write_all(&raw).map_err(|error| error.to_string())?;
            output.flush().map_err(|error| error.to_string())?;
            output.sync_all().map_err(|error| error.to_string())?;
            let source = name(OsStr::new(&temporary))?;
            let target = name(OsStr::new("journal.json"))?;
            // SAFETY: Both terminated names remain valid during the anchored journal rename.
            if unsafe {
                libc::renameat(
                    recovery.as_raw_fd(),
                    source.as_ptr(),
                    recovery.as_raw_fd(),
                    target.as_ptr(),
                )
            } != 0
            {
                return Err(std::io::Error::last_os_error().to_string());
            }
            recovery.sync_all().map_err(|error| error.to_string())?;
            Ok(())
        })();
        let temporary = name(OsStr::new(&temporary))?;
        // SAFETY: temporary is a terminated name relative to the open recovery directory.
        unsafe {
            libc::unlinkat(recovery.as_raw_fd(), temporary.as_ptr(), 0);
        }
        result
    }
    fn validate_journal(&self, recovery: &File) -> JobResult<()> {
        if fs::symlink_metadata(self.root.join(".lumen-deletion/journal.json")).is_ok() {
            let journal = open_at(
                recovery.as_raw_fd(),
                OsStr::new("journal.json"),
                libc::O_PATH | libc::O_NOFOLLOW,
                0,
            )?;
            let info = stat_fd(&journal)?;
            if info.st_mode & libc::S_IFMT != libc::S_IFREG
                // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
                || info.st_uid != unsafe { libc::getuid() }
                || info.st_mode & 0o077 != 0
            {
                return Err("Unsupported Trash recovery journal".into());
            }
        }
        Ok(())
    }
}

fn encode_history(history: &[Value]) -> JobResult<Vec<u8>> {
    let mut operations = serde_json::Map::new();
    for operation in history {
        let id = operation["id"]
            .as_str()
            .ok_or("Invalid Trash journal operation")?;
        operations.insert(id.into(), operation.clone());
    }
    let saved = json!({"version":1,"operations":operations});
    let raw = serde_json::to_vec(&saved).map_err(|error| error.to_string())?;
    if raw.len() > MAX_JOURNAL_BYTES {
        return Err("Trash operation journal is full; no new deletion can be started".into());
    }
    Ok(raw)
}

fn load_operations(recovery: &File) -> JobResult<Vec<Value>> {
    let mut journal = open_at(
        recovery.as_raw_fd(),
        OsStr::new("journal.json"),
        libc::O_RDONLY | libc::O_NOFOLLOW,
        0,
    )?;
    let info = stat_fd(&journal)?;
    if info.st_mode & libc::S_IFMT != libc::S_IFREG
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        || info.st_uid != unsafe { libc::getuid() }
        || info.st_mode & 0o077 != 0
        || info.st_size > MAX_JOURNAL_BYTES as i64
    {
        return Err("Unsupported Trash recovery journal".into());
    }
    let mut raw = Vec::new();
    Read::by_ref(&mut journal)
        .take(MAX_JOURNAL_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|error| error.to_string())?;
    if raw.len() > MAX_JOURNAL_BYTES
        || Facts::from_stat(&stat_fd(&journal)?) != Facts::from_stat(&info)
    {
        return Err("Trash recovery journal changed while it was read".into());
    }
    let saved: Value = serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
    if saved["version"] != 1 {
        return Err("Unsupported Trash journal".into());
    }
    let mut operations = saved["operations"]
        .as_object()
        .ok_or("Unsupported Trash journal")?
        .values()
        .cloned()
        .collect::<Vec<_>>();
    operations.sort_by(|left, right| {
        left["started"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&right["started"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for operation in &mut operations {
        mark_interrupted(operation);
    }
    Ok(operations)
}
fn mark_interrupted(operation: &mut Value) {
    if operation["state"] == "running" {
        operation["state"] = json!("interrupted");
        operation["message"] = json!(
            "Deletion was interrupted; remaining contents were kept. No destructive action was retried."
        );
        if let Some(items) = operation["items"].as_array_mut() {
            for item in items {
                if ["pending", "staging", "deleting"]
                    .contains(&item["state"].as_str().unwrap_or(""))
                {
                    item["state"] = json!("interrupted");
                    item["uncertain"] = json!(true);
                }
            }
        }
    }
}
