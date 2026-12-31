use super::{
    Arc, AtomicBool, HashSet, Inner, JobResult, Jobs, PathBuf, Value, fs, json,
    local_path, now, request_fingerprint, thread, uuid,
};
fn selected_paths(data: &Value, action: &str) -> JobResult<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    if data.get("paths").is_some() && !data["paths"].is_array() {
        return Err("Selected paths must be a list".into());
    }
    if let Some(items) = data["paths"].as_array() {
        for item in items {
            let path = local_path(item.as_str().ok_or("A local path is required")?)?;
            if seen.insert(path.clone()) {
                paths.push(path);
            }
        }
    }
    if action != "undo" && paths.is_empty() {
        return Err("Select at least one item".into());
    }
    if paths.len() > 5000 {
        return Err("Select no more than 5,000 items per operation".into());
    }
    paths.retain(|path| {
        !seen.iter().any(|other| {
            other != path
                && path.starts_with(other)
                && fs::symlink_metadata(other).is_ok_and(|info| info.is_dir())
        })
    });
    Ok(paths)
}
fn conflict_policy<'a>(data: &'a Value, action: &str) -> JobResult<&'a str> {
    if ["copy", "move"].contains(&action) {
        let destination = local_path(
            data["destination"]
                .as_str()
                .ok_or("A local path is required")?,
        )?;
        if !destination.is_dir() {
            return Err("The destination is not a folder".into());
        }
    }
    let conflict = if data.get("conflict").is_none() {
        "skip"
    } else {
        data["conflict"]
            .as_str()
            .ok_or("Choose Skip or Keep Both; replacement is not supported")?
    };
    if !["skip", "keep-both"].contains(&conflict) {
        return Err("Choose Skip or Keep Both; replacement is not supported".into());
    }
    Ok(conflict)
}
fn request_id(data: &Value) -> JobResult<Option<String>> {
    if !data.is_object() {
        return Err("File operation must be an object".into());
    }
    let request_id = match data.get("requestId") {
        None | Some(Value::Null) => None,
        Some(Value::String(value))
            if (1..=128).contains(&value.len())
                && value.bytes().all(|byte| (33..=126).contains(&byte)) =>
        {
            Some(value.to_owned())
        }
        _ => {
            return Err(
                "Request ID must contain 1 to 128 printable characters without spaces".into(),
            );
        }
    };
    Ok(request_id)
}
impl Jobs {
    pub fn start(self: &Arc<Self>, mut data: Value) -> JobResult<Value> {
        let request_id = request_id(&data)?;
        let action = data["operation"]
            .as_str()
            .ok_or("Unknown file operation")?
            .to_owned();
        if !["copy", "move", "trash", "restore", "undo", "extract"].contains(&action.as_str()) {
            return Err("Unknown file operation".into());
        }
        let paths = selected_paths(&data, &action)?;
        let conflict = conflict_policy(&data, &action)?;
        let id = uuid()?;
        let paths_json: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect();
        let fingerprint = request_fingerprint(
            &action,
            &paths_json,
            data.get("destination").cloned().unwrap_or(Value::Null),
            conflict,
        );
        data["paths"] = json!(paths_json);
        let token = Arc::new(AtomicBool::new(false));
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(existing_id) = existing_request(&inner, &request_id, &fingerprint)? {
                drop(inner);
                let mut state = self.state();
                state["job"] = existing_id;
                return Ok(state);
            }
            if inner
                .jobs
                .iter()
                .any(|job| ["running", "cancelling"].contains(&job["state"].as_str().unwrap_or("")))
            {
                return Err("Wait for the current file operation or cancel it first".into());
            }
            inner.tokens.insert(id.clone(), token);
            inner.jobs.push(
                json!({"id":id,"requestId":request_id,"requestFingerprint":fingerprint,
                "operation":action,"state":"running","total":paths.len(),
                "completed":0,"bytes":0,"current":"","errors":[],"selected":"","started":now()?,
                "sources":paths_json,"destination":data["destination"].as_str().unwrap_or("")}),
            );
            if self.persist(&inner).is_err() {
                inner.jobs.pop();
                inner.tokens.remove(&id);
                return Err("Unable to save operation history; no files were changed".into());
            }
        }
        let jobs = Arc::clone(self);
        let run_id = id.clone();
        thread::spawn(move || jobs.run(&run_id, &data));
        let mut state = self.state();
        state["job"] = json!(id);
        Ok(state)
    }
}
fn existing_request(
    inner: &Inner,
    request_id: &Option<String>,
    fingerprint: &str,
) -> JobResult<Option<Value>> {
    let Some(request_id) = request_id else {
        return Ok(None);
    };
    if let Some(existing) = inner
        .jobs
        .iter()
        .find(|job| job["requestId"].as_str() == Some(request_id))
    {
        if existing["requestFingerprint"].as_str() != Some(fingerprint) {
            return Err("Request ID was already used for a different operation".into());
        }
        return Ok(Some(existing["id"].clone()));
    }
    Ok(None)
}
