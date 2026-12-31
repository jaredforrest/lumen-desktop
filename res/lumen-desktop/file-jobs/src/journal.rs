use super::{
    File, HashMap, Inner, JobResult, Jobs, Mutex, OpenOptions, OpenOptionsExt,
    Ordering, Path, PathBuf, UndoEntry, Value, Write, fs, json, uuid,
};
fn restore_history(rows: Vec<Value>, jobs: &mut Vec<Value>) {
    for mut job in rows
        .into_iter()
        .rev()
        .take(40)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if !["id", "state", "operation", "errors", "started"]
            .iter()
            .all(|key| job.get(*key).is_some())
        {
            continue;
        }
        if ["running", "cancelling"].contains(&job["state"].as_str().unwrap_or("")) {
            job["state"] = json!("interrupted");
            if let Some(errors) = job["errors"].as_array_mut() {
                errors.push(json!("Interrupted by a service or system exit. Check source and destination before \
                    retrying; no files were automatically changed during recovery."));
            }
        }
        jobs.push(job);
    }
}
impl Jobs {
    pub(super) fn lock_jobs(&self) -> JobResult<std::sync::MutexGuard<'_, Inner>> {
        self.inner.lock().map_err(|poison| {
            // Only signal cancellation. A failed worker may have partially updated the journal.
            for token in poison.get_ref().tokens.values() {
                token.store(true, Ordering::SeqCst);
            }
            "File operation state is unavailable. Restart Files and check the affected paths.".into()
        })
    }

    pub fn new(journal: Option<PathBuf>) -> Self {
        let mut jobs = Vec::new();
        let mut warning = String::new();
        if let Some(path) = &journal {
            if path.exists() {
                match fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok()) {
Some(rows)=>restore_history(rows,&mut jobs),
                None => warning = "File-operation history could not be read; existing files were not changed.".into(),
            }
            }
        }
        Self {
            inner: Mutex::new(Inner {
                jobs,
                tokens: HashMap::new(),
                undo: Vec::new(),
                warning,
            }),
            journal,
        }
    }

    pub(super) fn persist(&self, inner: &Inner) -> JobResult<()> {
        let Some(path) = &self.journal else {
            return Ok(());
        };
        let parent = path.parent().ok_or("Invalid journal path")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let temp = parent.join(format!(".file-jobs-{}", uuid()?));
        let result = (|| {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(&temp)
                .map_err(|error| error.to_string())?;
            serde_json::to_writer(
                &mut file,
                &inner.jobs[inner.jobs.len().saturating_sub(40)..],
            )
            .map_err(|error| error.to_string())?;
            file.flush().map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
            fs::rename(&temp, path).map_err(|error| error.to_string())?;
            File::open(parent)
                .and_then(|file| file.sync_all())
                .map_err(|error| error.to_string())
        })();
        if temp.exists() {
            let _ = fs::remove_file(temp);
        }
        result
    }

    pub fn state(&self) -> Value {
        let inner = match self.lock_jobs() {
            Ok(inner) => inner,
            Err(message) => return json!({
                "jobs": [], "canUndo": false, "undoKind": null,
                "undoLabel": "Undo Last Move", "historyWarning": message
            }),
        };
        json!({"jobs":inner.jobs,"canUndo":!inner.undo.is_empty(),"undoKind":inner.undo.last().map(UndoEntry::kind),
                "undoLabel":inner.undo.last().map(UndoEntry::label).unwrap_or_else(||"Undo Last Move".into()),
                "historyWarning":inner.warning})
    }

    pub(super) fn update(&self, id: &str, fields: Value) {
        let Ok(mut inner) = self.lock_jobs() else { return };
        if let Some(job) = inner.jobs.iter_mut().find(|job| job["id"] == id) {
            if let (Some(target), Some(source)) = (job.as_object_mut(), fields.as_object()) {
                for (key, value) in source {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
        if self.persist(&inner).is_err() {
            inner.warning = "File-operation history could not be saved; check disk space.".into();
        }
    }

    pub(super) fn recovery(&self, id: &str, path: &Path, message: &str) -> JobResult<()> {
        let mut inner = self.lock_jobs()?;
        let job = inner
            .jobs
            .iter_mut()
            .find(|job| job["id"] == id)
            .ok_or("Copy Undo job is no longer available")?;
        job["recoveryPath"] = json!(path);
        job["undoMessage"] = json!(message);
        self.persist(&inner)
            .map_err(|error| format!("Unable to save Copy Undo recovery details: {error}"))
    }

    pub(super) fn cancelled(&self, id: &str) -> bool {
        let Ok(inner) = self.lock_jobs() else { return true };
        inner.tokens
            .get(id)
            .is_some_and(|token| token.load(Ordering::SeqCst))
    }

    pub fn cancel(&self, id: &str) -> Value {
        if let Ok(inner) = self.lock_jobs() {
            if let Some(token) = inner.tokens.get(id) {
                token.store(true, Ordering::SeqCst);
            }
        }
        self.state()
    }

    pub fn cancel_all(&self) {
        let Ok(inner) = self.lock_jobs() else { return };
        for token in inner.tokens.values() {
            token.store(true, Ordering::SeqCst);
        }
    }

    pub(super) fn check(&self, id: &str) -> JobResult<()> {
        if self.cancelled(id) {
            Err("Cancelled; uncopied source data was kept".into())
        } else {
            Ok(())
        }
    }

    pub(super) fn add_bytes(&self, id: &str, count: usize) {
        let Ok(mut inner) = self.lock_jobs() else { return };
        if let Some(job) = inner.jobs.iter_mut().find(|job| job["id"] == id) {
            job["bytes"] = json!(job["bytes"].as_u64().unwrap_or(0) + count as u64);
        }
    }
}

#[cfg(test)]
#[test]
fn poisoned_history_stops_work_and_disables_undo() -> JobResult<()> {
    let jobs = Jobs::new(None);
    let token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    jobs.lock_jobs()?.tokens.insert("pending".into(), token.clone());
    let failure = std::panic::catch_unwind(|| {
        let _guard = jobs.inner.lock();
        panic!("simulate worker failure");
    });
    assert!(failure.is_err());
    assert!(jobs.check("pending").is_err());
    assert!(token.load(Ordering::SeqCst));
    assert!(jobs.lock_jobs().is_err());
    let state = jobs.cancel("pending");
    assert_eq!(state["canUndo"], false);
    assert!(state["historyWarning"].as_str().is_some_and(|s| s.contains("unavailable")));
    Ok(())
}
