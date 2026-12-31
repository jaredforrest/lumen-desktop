use super::{JobResult, Jobs, UndoEntry, Value, copy_undo, json, local_path, snapshot};
impl Jobs {
    pub(super) fn run(&self, id: &str, data: &Value) {
        let action = data["operation"].as_str().unwrap_or("");
        let mut errors = Vec::new();
        let mut records = Vec::new();
        let result = if action == "undo" {
            self.undo(id)
        } else {
            self.run_items(id, data, action, &mut records, &mut errors)
        };
        {
            let mut inner = self.inner.lock().unwrap();
            inner.undo.extend(records);
            let surplus = inner.undo.len().saturating_sub(20);
            if surplus > 0 {
                inner.undo.drain(..surplus);
            }
        }
        match result {
            Ok(()) => self.update(
                id,
                json!({"state":if errors.is_empty() {"complete"} else {"partial"},"errors":errors}),
            ),
            Err(error) => {
                errors.push(error.clone());
                self.update(
                    id,
                    json!({"state":if error.starts_with("Cancelled;") {"cancelled"}
                            else {"failed"},"errors":errors}),
                );
            }
        }
        let mut inner = self.inner.lock().unwrap();
        while inner.jobs.len() > 40 {
            inner.jobs.remove(0);
        }
        inner.tokens.remove(id);
    }
    fn undo(&self, id: &str) -> JobResult<()> {
        let record = self
            .inner
            .lock()
            .unwrap()
            .undo
            .last()
            .cloned()
            .ok_or("No reversible copy or move is available")?;
        match record {
            UndoEntry::Move(record) => {
                if snapshot(&record.destination)? != record.expected {
                    return Err("The moved item has changed; Undo cannot safely restore it".into());
                }
                self.transfer(id, &record.destination, &record.source, true, "skip")?;
                self.inner.lock().unwrap().undo.pop();
                self.update(id, json!({"completed":1,"selected":record.source}));
            }
            UndoEntry::Copy(record) => match record.undo(
                || self.check(id),
                |path, message| self.recovery(id, path, message),
            ) {
                copy_undo::Outcome::Complete(path) => {
                    self.inner.lock().unwrap().undo.pop();
                    self.update(id,json!({"completed":1,"recoveryPath":path,
                                "undoMessage":
                                "Copy undone. The copied item is in Trash; use Put Back to restore it."}));
                }
                copy_undo::Outcome::Refused(error) => {
                    self.update(id, json!({"undoMessage":error}));
                    return Err(error);
                }
                copy_undo::Outcome::Preserved { path, error } => {
                    self.inner.lock().unwrap().undo.pop();
                    self.update(id, json!({"recoveryPath":path,"undoMessage":error}));
                    return Err(error);
                }
            },
        }
        Ok(())
    }
    fn run_items(
        &self,
        id: &str,
        data: &Value,
        action: &str,
        records: &mut Vec<UndoEntry>,
        errors: &mut Vec<String>,
    ) -> JobResult<()> {
        for value in data["paths"].as_array().ok_or("Missing paths")? {
            self.check(id)?;
            let path = local_path(value.as_str().ok_or("Invalid path")?)?;
            self.update(
                id,
                json!({"current":path.file_name().unwrap_or_default().to_string_lossy()}),
            );
            let item = self.perform(id, data, action, &path, records);
            match item {
                Ok(target) => {
                    let completed = self
                        .inner
                        .lock()
                        .unwrap()
                        .jobs
                        .iter()
                        .find(|job| job["id"] == id)
                        .and_then(|job| job["completed"].as_u64())
                        .unwrap_or(0)
                        + 1;
                    self.update(id, json!({"completed":completed,
                                "selected":target.map(|p| p.to_string_lossy().to_string()).unwrap_or_default()}));
                }
                Err(error) if error.starts_with("Cancelled;") => return Err(error),
                Err(error) => errors.push(format!(
                    "{}: {error}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
        Ok(())
    }
}
