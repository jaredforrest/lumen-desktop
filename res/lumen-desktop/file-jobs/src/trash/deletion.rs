use super::{
    AsRawFd, Budget, Captured, DELETE_SECONDS, Duration, Facts, File, Instant, JobResult, Ordering,
    OsStr, Plan, Trash, Value, capture, delete_tree, directory, error_fields, json, mkdir_at, name,
    observed, remove_at, rename_exact,
};
mod staging;
struct Deletion<'a> {
    service: &'a Trash,
    token: &'a str,
    index: usize,
    files: &'a File,
    info: &'a File,
    recovery: &'a File,
    deadline: Instant,
    mount: u64,
    captured: &'a Captured,
    stage_name: String,
    staged_data: bool,
    staged_info: bool,
    outcome: Value,
}

impl Trash {
    fn update_outcome(&self, token: &str, index: usize, outcome: &Value) -> JobResult<()> {
        let mut inner = self.state()?;
        let operation = inner
            .history
            .iter_mut()
            .find(|entry| entry["id"] == token)
            .ok_or("Trash operation is no longer in the retained journal")?;
        operation["items"][index] = outcome.clone();
        self.persist(&mut inner)
    }

    pub(super) fn run(&self, token: &str, plan: Plan) {
        let deadline = Instant::now() + Duration::from_secs(DELETE_SECONDS);
        let result = self.delete_plan(token, &plan, deadline);
        self.finish_operation(token, result);
    }
    fn delete_plan(&self, token: &str, plan: &Plan, deadline: Instant) -> JobResult<()> {
        let (root, files, info, recovery) = {
            let mut inner = self.state()?;
            let (root, files, info, _) = self.roots(&mut inner, Some(plan.roots))?;
            let recovery = self.recovery(&mut inner, &root, false)?;
            (root, files, info, recovery)
        };
        let _root = root;
        for (index, captured) in plan.items.iter().enumerate() {
            Deletion {
                service: self,
                token,
                index,
                files: &files,
                info: &info,
                recovery: &recovery,
                deadline,
                mount: plan.roots[0].mount,
                captured,
                stage_name: format!("{token}-{index}"),
                staged_data: false,
                staged_info: false,
                outcome: plan.outcomes[index].clone(),
            }
            .run()?;
        }
        Ok(())
    }
    pub(super) fn finish_operation(&self, token: &str, result: JobResult<()>) {
        // Leave the durable journal untouched for recovery if the worker lost state.
        let Ok(mut inner) = self.state() else { return };
        if let Some(operation) = inner.history.iter_mut().find(|entry| entry["id"] == token) {
            finish_status(operation, result);
        }
        inner.active = None;
        if self.persist(&mut inner).is_err() {
            if let Some(operation) = inner.history.iter_mut().find(|entry| entry["id"] == token) {
                operation["state"] = json!("interrupted");
                operation["message"] = json!(
                    "The operation result could not be saved; inspect Trash and recovery locations before any new \
                        confirmation"
                );
            }
        }
    }
}

fn finish_status(operation: &mut Value, result: JobResult<()>) {
    match result {
        Ok(()) => {
            let complete = operation["items"]
                .as_array()
                .is_some_and(|items| items.iter().all(|item| item["state"] == "deleted"));
            operation["state"] = json!(if complete { "complete" } else { "partial" });
            operation["message"] = json!(if complete {
                "Confirmed items were permanently deleted"
            } else {
                "Some items were kept or only partly deleted; inspect each result and recovery location"
            });
        }
        Err(error) => {
            operation["state"] = json!("failed");
            operation["message"] = json!(error.chars().take(1024).collect::<String>());
            if let Some(items) = operation["items"].as_array_mut() {
                for item in items {
                    if item["state"] == "pending" {
                        item["state"] = json!("kept");
                        let fields = error_fields(&error);
                        item["error"] = fields["error"].clone();
                        item["errorTruncated"] = fields["errorTruncated"].clone();
                    }
                }
            }
        }
    }
}

impl Deletion<'_> {
    fn run(mut self) -> JobResult<()> {
        if let Err(error) = self.remove() {
            self.failed(error);
        }
        self.service
            .update_outcome(self.token, self.index, &self.outcome)
    }
    fn failed(&mut self, error: String) {
        let outcome = &mut self.outcome;
        outcome["state"] = json!(if outcome["removedNodes"].as_u64().unwrap_or(0) > 0 {
            "partial"
        } else {
            "kept"
        });
        let fields = error_fields(&error);
        outcome["error"] = fields["error"].clone();
        outcome["errorTruncated"] = fields["errorTruncated"].clone();
        if self.staged_data && outcome["removedNodes"] == 0 {
            if let Err(recovery_error) = self.restore() {
                let outcome = &mut self.outcome;
                let original_truncated = outcome["errorTruncated"] == true;
                let fields = error_fields(&format!(
                    "{}; remaining item kept at recovery location: {recovery_error}",
                    outcome["error"].as_str().unwrap_or("")
                ));
                outcome["error"] = fields["error"].clone();
                outcome["errorTruncated"] =
                    json!(original_truncated || fields["errorTruncated"] == true);
            }
        }
    }

    fn restore(&mut self) -> JobResult<()> {
        let Self {
            service,
            recovery,
            stage_name,
            captured,
            files,
            info,
            staged_info,
            outcome,
            ..
        } = self;
        let stage = directory(recovery.as_raw_fd(), OsStr::new(stage_name), true)?;
        rename_exact("data", &stage, &captured.name, files)?;
        outcome["payloadPath"] = json!(service.root.join("files").join(&captured.name));
        if *staged_info {
            rename_exact("record.trashinfo", &stage, &captured.metadata, info)?;
            outcome["metadataPath"] = json!(service.root.join("info").join(&captured.metadata));
        }
        drop(stage);
        let stage = name(OsStr::new(stage_name))?;
        // SAFETY: Recovery stays open and stage is a terminated relative directory name.
        if unsafe { libc::unlinkat(recovery.as_raw_fd(), stage.as_ptr(), libc::AT_REMOVEDIR) } != 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        files.sync_all().map_err(|error| error.to_string())?;
        info.sync_all().map_err(|error| error.to_string())?;
        recovery.sync_all().map_err(|error| error.to_string())?;
        outcome["recoveryPath"] = json!("");
        Ok(())
    }
}
