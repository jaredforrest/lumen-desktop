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
        let inner = self.inner.lock().unwrap();
        json!({"jobs":inner.jobs,"canUndo":!inner.undo.is_empty(),"undoKind":inner.undo.last().map(UndoEntry::kind),
                "undoLabel":inner.undo.last().map(UndoEntry::label).unwrap_or_else(||"Undo Last Move".into()),
                "historyWarning":inner.warning})
    }

    pub(super) fn update(&self, id: &str, fields: Value) {
        let mut inner = self.inner.lock().unwrap();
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
        let mut inner = self.inner.lock().unwrap();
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
        self.inner
            .lock()
            .unwrap()
            .tokens
            .get(id)
            .is_some_and(|token| token.load(Ordering::SeqCst))
    }

    pub fn cancel(&self, id: &str) -> Value {
        if let Some(token) = self.inner.lock().unwrap().tokens.get(id) {
            token.store(true, Ordering::SeqCst);
        }
        self.state()
    }

    pub fn cancel_all(&self) {
        for token in self.inner.lock().unwrap().tokens.values() {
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
        let mut inner = self.inner.lock().unwrap();
        if let Some(job) = inner.jobs.iter_mut().find(|job| job["id"] == id) {
            job["bytes"] = json!(job["bytes"].as_u64().unwrap_or(0) + count as u64);
        }
    }
}
