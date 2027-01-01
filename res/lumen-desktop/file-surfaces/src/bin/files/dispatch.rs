use super::{Facts, Path, PathBuf, Service, Value, env, files, json, required};
impl Service {
    pub(super) fn handle(&self, request: &Value) -> Result<Value, String> {
        match request["action"].as_str().unwrap_or("") {
            "preferences" | "save-preferences" => {
                let root = env::var_os("XDG_STATE_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
                    });
                files::preferences(request, &root)
            }
            "list" | "column-list" => self.list(request),
            "folder-stack-action" => self.folder_stack(request),
            "job-start" | "job-status" | "job-cancel" => self.jobs(request),
            "clipboard-read" | "clipboard-write" | "clipboard-paste" | "drop" => {
                self.clipboard_action(request)
            }
            "preview" => self.run_json(
                "lumen-file-preview",
                &[
                    request["path"].as_str().ok_or("A local path is required")?,
                    &request["page"].as_u64().unwrap_or(1).to_string(),
                ],
                None,
                12,
            ),
            "volumes" => Ok(self.volumes()),
            "eject" => self.eject(Path::new(
                request["path"].as_str().ok_or("A local path is required")?,
            )),
            "retire-actions" | "applications" | "open-with" | "set-default" => {
                self.capability_action(request)
            }
            "rename-preview" | "rename-confirm" | "rename-cancel" => self.batch_rename(request),
            action => self.local_action(request, action),
        }
    }
    fn list(&self, request: &Value) -> Result<Value, String> {
        let result = files::listing(
            request,
            |value| self.tag(value),
            || {
                let command =
                    env::var("LUMEN_FILE_JOBS_BIN").unwrap_or_else(|_| "lumen-file-jobs".into());
                self.run_json(&command, &["trash-items"], None, 8)
            },
        )?;
        if request["action"] == "list"
            && *self.latest_list.lock().map_err(|_| "Folder tracking is unavailable")? == request["id"]
        {
            let path = if result["path"] == "trash:" {
                env::var_os("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
                    })
                    .join("Trash/files")
            } else {
                PathBuf::from(result["path"].as_str().ok_or("Invalid listed folder")?)
            };
            if let Ok(mut watch) = self.watch.lock() {
                let _ = watch.set(path);
            }
        }
        Ok(result)
    }
    fn folder_stack(&self, request: &Value) -> Result<Value, String> {
        let path = PathBuf::from(required(request, "path")?);
        let expected = Facts::parse(&request["facts"]).map_err(|error| error.to_string())?;
        let key = self
            .actions
            .capture(&path, Some(expected), None)
            .map_err(|error| error.to_string())?;
        let result = (|| {
            let selected = self
                .actions
                .selected(&key)
                .map_err(|error| error.to_string())?;
            if (selected.facts.0[2] as u32 & libc::S_IFMT) == libc::S_IFDIR {
                Ok(json!({"folder":selected.path,"expectedFacts":selected.facts.wire()}))
            } else {
                self.actions
                    .dispatch(&key, "open", None, None)
                    .map_err(|error| error.to_string())
            }
        })();
        self.actions.retire(&[key]);
        result
    }
    fn batch_rename(&self, request: &Value) -> Result<Value, String> {
        let mut value = request.clone();
        value["id"] = json!(1);
        let mut result = self.rename.lock().map_err(|_| "Batch rename is unavailable")?.request(&value)?;
        if let Some(error) = result["error"].as_str() {
            return Err(error.to_owned());
        }
        if let Some(map) = result.as_object_mut() {
            map.remove("id");
            map.remove("action");
        }
        Ok(result)
    }
    fn clipboard_action(&self, request: &Value) -> Result<Value, String> {
        match request["action"].as_str().unwrap_or(""){
            "clipboard-read" => self.clipboard(&json!({"action":"read"})),
            "clipboard-write" => self.clipboard(&json!({"action":"write","paths":request["paths"],
                        "operation":request["operation"]})),
            "clipboard-paste" => {
                let mut value = self.clipboard(&json!({"action":"read"}))?;
                value["action"] = json!("job-start");
                value["destination"] = request["destination"].clone();
                value["conflict"] = request.get("conflict").cloned().unwrap_or(json!("skip"));
                value["requestId"] = request["requestId"].clone();
                self.jobs(&value)
            }
            "drop" => {
                let paths = self.clipboard(&json!({"action":"parse-uris","uris":request["uris"]}))?["paths"].clone();
                self.jobs(&json!({"action":"job-start","operation":"copy","paths":paths,
                            "destination":request["destination"],"requestId":request["requestId"]}))
            }
_=>Err("Unsupported Files action".into())}
    }
    fn capability_action(&self, request: &Value) -> Result<Value, String> {
        match request["action"].as_str().unwrap_or("") {
            "retire-actions" => {
                let keys: Vec<String> = request["capabilities"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|value| value.as_str().map(ToOwned::to_owned))
                    .collect();
                self.actions.retire(&keys);
                Ok(json!({"ok":true}))
            }
            "applications" => {
                let path =
                    files::local_path(request["path"].as_str().ok_or("A local path is required")?)?;
                let expected =
                    Facts::parse(&request["facts"]).map_err(|error| error.to_string())?;
                let key = self
                    .actions
                    .capture(&path, Some(expected), None)
                    .map_err(|error| error.to_string())?;
                match self.actions.applications(&key) {
                    Ok(mut result) => {
                        result["capability"] = json!(key);
                        result["generation"] = json!(self.actions.generation());
                        Ok(result)
                    }
                    Err(error) => {
                        self.actions.retire(&[key]);
                        Err(error.to_string())
                    }
                }
            }
            "open-with" | "set-default" => {
                let key = request["capability"]
                    .as_str()
                    .ok_or("This captured selection is no longer available")?;
                let result = self
                    .actions
                    .dispatch(
                        key,
                        request["action"].as_str().unwrap_or(""),
                        request["application"].as_str(),
                        request["choice"].as_str(),
                    )
                    .map_err(|error| error.to_string());
                self.actions.retire(&[key.to_owned()]);
                result
            }
            _ => Err("Unsupported Files action".into()),
        }
    }
}
