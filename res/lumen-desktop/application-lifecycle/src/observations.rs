use super::{
    BTreeSet, Lifecycle, MAX_APP_IDS, MAX_PROCESSES, Process, Value, exited, pidfd,
    process_identity, valid_app_id,
};
impl Lifecycle {
    pub fn observe(&mut self, node: &Value) {
        if node["shell"] != "xdg_shell" || !node["window"].is_null() {
            return;
        }
        let Some(app) = node["app_id"].as_str().filter(|app| valid_app_id(app)) else {
            return;
        };
        let Some(pid) = node["pid"]
            .as_u64()
            .filter(|pid| *pid >= 2 && *pid <= u32::MAX as u64)
            .map(|pid| pid as u32)
        else {
            return;
        };
        let Ok(identity) = process_identity(pid) else {
            return;
        };
        if self
            .processes
            .get(&pid)
            .is_some_and(|process| exited(&process.handle) || process.identity != identity)
        {
            self.processes.remove(&pid);
        }
        if !self.processes.contains_key(&pid) {
            if self.processes.len() >= MAX_PROCESSES {
                return;
            }
            let Ok(handle) = pidfd(pid) else {
                return;
            };
            if exited(&handle) || process_identity(pid).ok().as_ref() != Some(&identity) {
                return;
            }
            self.processes.insert(
                pid,
                Process {
                    identity,
                    handle,
                    apps: BTreeSet::new(),
                },
            );
        }
        if let Some(process) = self.processes.get_mut(&pid) {
            if process.apps.len() < MAX_APP_IDS || process.apps.contains(app) {
                process.apps.insert(app.to_owned());
            }
        }
    }
    pub fn recover(&mut self, epoch: &str, rows: &[Value]) {
        if self.epoch.as_deref() != Some(epoch) {
            self.close();
            self.epoch = Some(epoch.into());
        }
        for row in rows {
            let identity = &row["identity"];
            let Some(pid) = identity["pid"].as_u64().map(|pid| pid as u32) else {
                continue;
            };
            if process_identity(pid).ok().as_ref() != Some(identity) {
                continue;
            }
            let Ok(handle) = pidfd(pid) else {
                continue;
            };
            if exited(&handle) || process_identity(pid).ok().as_ref() != Some(identity) {
                continue;
            }
            let Some(apps) = row["apps"].as_array() else {
                continue;
            };
            self.processes.insert(
                pid,
                Process {
                    identity: identity.clone(),
                    handle,
                    apps: apps
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                },
            );
        }
        self.prune();
    }
    pub fn refresh(&mut self, epoch: &str, nodes: &[Value]) -> Vec<Value> {
        if self.epoch.as_deref() != Some(epoch) {
            self.close();
            self.epoch = Some(epoch.into());
        }
        for node in nodes {
            self.observe(node);
        }
        self.windows.clear();
        for node in nodes {
            if node["shell"] == "xdg_shell" {
                if let (Some(pid), Some(app)) = (
                    node["pid"].as_u64().filter(|pid| *pid <= u32::MAX as u64),
                    node["app_id"].as_str().filter(|app| !app.is_empty()),
                ) {
                    self.windows
                        .entry((pid as u32, app.to_owned()))
                        .or_default()
                        .push(node["id"].clone());
                }
            }
        }
        self.prune();
        for node in nodes {
            if node["shell"] != "xdg_shell" || !node["window"].is_null() {
                continue;
            }
            let (Some(id), Some(pid), Some(app)) = (
                node["id"].as_i64().filter(|id| *id > 0),
                node["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()),
                node["app_id"].as_str(),
            ) else {
                continue;
            };
            let Some(process) = self.processes.get(&pid).filter(|p| p.apps.contains(app)) else {
                continue;
            };
            let witness = (pid, process.identity.clone(), app.to_owned());
            if let Some(previous) = self.focus_witnesses.get_mut(&id) {
                if previous.as_ref() != Some(&witness) {
                    *previous = None;
                }
            } else if self.focus_witnesses.len() < 4096 {
                self.focus_witnesses.insert(id, Some(witness));
            }
        }
        let native = nodes
            .iter()
            .filter_map(|node| self.native_record(node))
            .collect::<Vec<_>>();
        self.window_history.reconcile(&native);
        self.current_source_focus = self.source_focus(nodes);
        self.native_coverage_complete = self.native_coverage_complete(nodes);
        self.inventory.refresh(nodes);
        self.rows()
    }
    pub fn prune(&mut self) {
        self.processes.retain(|pid, process| {
            !exited(&process.handle)
                && process_identity(*pid).ok().as_ref() == Some(&process.identity)
        });
        for witness in self.focus_witnesses.values_mut() {
            if witness.as_ref().is_some_and(|(pid, identity, app)| {
                !self
                    .processes
                    .get(pid)
                    .is_some_and(|p| p.identity == *identity && p.apps.contains(app))
            }) {
                *witness = None;
            }
        }
        let rows = self.rows();
        self.activation_history.prune(&rows);
        self.window_history.retain_processes(&self.records());
    }
}
