use super::{
    Control, HashMap, HashSet, LIFETIME, MAX_WINDOWS, MetadataExt,
    OpenOptions, OpenOptionsExt, Result, Value, Write, application_id, fs,
    identity, json, now, pidfd, terminate, token, tree, valid_token, verified_window_pid,
};

fn selected_window<'a>(descriptor: &'a Value, nodes: &[Value]) -> Result<(&'a str, u64, u64)> {
    let row = descriptor
        .as_object()
        .filter(|row| row.len() == 2 && row.contains_key("appId") && row.contains_key("title"))
        .ok_or("Invalid selected window")?;
    let app = row["appId"]
        .as_str()
        .filter(|app| !app.is_empty() && app.len() <= 256)
        .ok_or("Invalid selected window")?;
    let title = row["title"]
        .as_str()
        .filter(|title| title.len() <= 8192)
        .ok_or("Invalid selected window")?;
    let matches = nodes
        .iter()
        .filter(|node| application_id(node) == Some(app) && node["name"] == title)
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err("The selected window changed or is ambiguous; select it again".into());
    }
    let node = matches[0];
    if app == "org.quickshell" {
        return Err("Force Quit is available only for external native applications".into());
    }
    let pid = verified_window_pid(node)?;
    let id = node["id"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("Invalid compositor identity")?;
    Ok((app, pid, id))
}
impl Control {
    pub(super) fn prepare(&self, descriptors: &Value) -> Result<Value> {
        let descriptors = descriptors
            .as_array()
            .filter(|rows| !rows.is_empty() && rows.len() <= MAX_WINDOWS)
            .ok_or("Select a running application with windows")?;
        let (epoch, nodes) = tree()?;
        let mut selected = Vec::new();
        let mut app_ids = HashSet::new();
        let mut selected_ids = HashSet::new();
        let mut pids = HashSet::new();
        for descriptor in descriptors {
            let (app, pid, id) = selected_window(descriptor, &nodes)?;
            if !selected_ids.insert(id) {
                return Err("A window was selected more than once".into());
            }
            selected.push(json!({"id":id,"pid":pid,"app_id":app}));
            app_ids.insert(app);
            pids.insert(pid);
        }
        if app_ids.len() != 1 {
            return Err("Select windows from one application at a time".into());
        }
        if nodes.iter().any(|node| {
            node["pid"].as_u64().is_some_and(|pid| pids.contains(&pid))
                && !node["id"]
                    .as_u64()
                    .is_some_and(|id| selected_ids.contains(&id))
        }) {
            return Err(
                "This process also owns unselected windows; select the whole application or close those windows first"
                    .into());
        }
        let mut sorted = pids.into_iter().collect::<Vec<_>>();
        sorted.sort_unstable();
        let processes = sorted
            .into_iter()
            .map(identity)
            .collect::<Result<Vec<_>>>()?;
        let receipt = json!({"version":1,"created":now(),"epoch":epoch,"windows":selected,"processes":processes});

        self.store(receipt)
    }
    fn store(&self, receipt: Value) -> Result<Value> {
        let (windows, processes) = receipt_rows(&receipt)?;
        self.locked(||{
            for item in fs::read_dir(&self.directory).map_err(|error|error.to_string())? {
                let item=item.map_err(|error|error.to_string())?;
                let name=item.file_name();let name=name.to_string_lossy();
                if valid_token(&name) && item.metadata().is_ok_and(
                    |info|info.mtime()< (std::time::SystemTime::now().duration_since(
                            std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64)-LIFETIME as i64){
                    let _=fs::remove_file(item.path());}
            }
            let name=token()?;let path=self.receipt(&name)?;
            let mut file=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(
                libc::O_NOFOLLOW).open(path).map_err(|error|error.to_string())?;
            serde_json::to_writer(&mut file,&receipt).map_err(|error|error.to_string())?;
            file.flush().map_err(|error|error.to_string())?;
            Ok(json!({"token":name,"processCount":processes.len(),
                        "windowCount":windows.len(),"expiresIn":LIFETIME as u64}))
        })
    }
    pub(super) fn confirm(&self, value: &str) -> Result<Value> {
        self.locked(|| {
            let receipt = self.read(value)?;
            fs::remove_file(self.receipt(value)?).map_err(|error| error.to_string())?;
            let (epoch, nodes) = tree()?;
            if receipt["epoch"] != epoch {
                return Err("The desktop session changed; select the application again".into());
            }
            let (windows, processes) = receipt_rows(&receipt)?;
            verify_windows(windows, processes, &nodes)?;
            let mut handles = Vec::new();
            for process in processes {
                let pid = process["pid"].as_u64().ok_or("Invalid process record")?;
                let handle = pidfd(pid)?;
                handles.push(handle);
                if identity(pid)? != *process {
                    return Err(
                        "Application process identity changed; nothing was terminated".into(),
                    );
                }
            }
            let mut terminated = 0;
            let mut exited = 0;
            for handle in &handles {
                if terminate(handle)? {
                    terminated += 1
                } else {
                    exited += 1
                }
            }
            Ok(json!({"terminationRequested":terminated,"alreadyExited":exited}))
        })
    }
}

fn receipt_rows(receipt: &Value) -> Result<(&[Value], &[Value])> {
    let windows = receipt["windows"].as_array().ok_or("Missing window records")?;
    let processes = receipt["processes"].as_array().ok_or("Missing process records")?;
    Ok((windows, processes))
}

fn verify_windows(windows: &[Value], processes: &[Value], nodes: &[Value]) -> Result<()> {
    let selected_ids = windows
        .iter()
        .filter_map(|window| window["id"].as_u64())
        .collect::<HashSet<_>>();
    let selected_pids = processes
        .iter()
        .filter_map(|process| process["pid"].as_u64())
        .collect::<HashSet<_>>();
    let by_id = nodes
        .iter()
        .filter_map(|node| node["id"].as_u64().map(|id| (id, node)))
        .collect::<HashMap<_, _>>();
    for window in windows {
        let node = window["id"]
            .as_u64()
            .and_then(|id| by_id.get(&id))
            .ok_or("The selected application windows changed; select them again")?;
        if verified_window_pid(node)? != window["pid"].as_u64().unwrap_or(0)
            || application_id(node) != window["app_id"].as_str()
        {
            return Err("The selected application windows changed; select them again".into());
        }
    }
    if nodes.iter().any(|node| {
        node["pid"]
            .as_u64()
            .is_some_and(|pid| selected_pids.contains(&pid))
            && !node["id"]
                .as_u64()
                .is_some_and(|id| selected_ids.contains(&id))
    }) {
        return Err(
            "The application process now owns other windows; review the selection again".into(),
        );
    }
    Ok(())
}
