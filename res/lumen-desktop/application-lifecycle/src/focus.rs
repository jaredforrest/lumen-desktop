use super::{
    BTreeMap, Digest, Lifecycle, Process, Result, Sha256, Value, exited, json, process_identity,
};
impl Lifecycle {
    pub fn observe_focus(&mut self, nodes: &[Value]) {
        let Some(node) = nodes.iter().find(|node| {
            node["focused"] == true && node["shell"] == "xdg_shell" && node["window"].is_null()
        }) else {
            return;
        };
        let Some(app) = node["app_id"].as_str() else {
            return;
        };
        let Some(pid) = node["pid"].as_u64().and_then(|n| u32::try_from(n).ok()) else {
            return;
        };
        let Some(process) = self.processes.get(&pid) else {
            return;
        };
        if exited(&process.handle)
            || process_identity(pid).ok().as_ref() != Some(&process.identity)
            || !process.apps.contains(app)
        {
            return;
        }
        let rows = self.rows();
        self.activation_history.promote(app, &rows);
        if let Some(record) = self.native_record(node) {
            self.window_history.promote(record);
        }
    }
    pub fn observe_focus_event(&mut self, event: &Value) {
        if event["change"] != "focus" {
            return;
        }
        let focused = &event["container"];
        // A previously verified surface can close before its queued focus
        // receipt arrives. Retain only bounded in-memory process witnesses;
        // neither unknown surfaces nor new processes inherit that receipt.
        let Some(id) = focused["id"].as_i64() else {
            return;
        };
        let Some(Some((pid, identity, app))) = self.focus_witnesses.get(&id) else {
            return;
        };
        if focused["pid"].as_u64() != Some(*pid as u64)
            || focused["app_id"].as_str() != Some(app)
            || !self
                .processes
                .get(pid)
                .is_some_and(|p| p.identity == *identity)
        {
            return;
        }
        self.observe_focus(std::slice::from_ref(focused));
    }
    pub fn records(&self) -> Vec<Value> {
        self.processes
            .values()
            .map(|process| {
                json!({"identity":process.identity,
                    "apps":process.apps.iter().collect::<Vec<_>>()})
            })
            .collect()
    }
    pub fn rows(&self) -> Vec<Value> {
        let mut apps: BTreeMap<String, (usize, usize, Vec<String>, bool)> = BTreeMap::new();
        for (pid, process) in &self.processes {
            for app in &process.apps {
                let count = self.windows.get(&(*pid, app.clone())).map_or(0, Vec::len);
                if process.apps.len() > 1 && count == 0 {
                    continue;
                }
                let item = apps.entry(app.clone()).or_default();
                item.0 += count;
                item.1 += 1;
                item.2.push(format!(
                    "{:x}",
                    Sha256::digest(serde_json::to_vec(&process.identity).unwrap_or_default())
                ));
                item.3 |= process.apps.len() > 1;
            }
        }
        apps.into_iter().map(|(app,(windows,processes,mut ids,shared))|{ids.sort();
                json!({"appId":app,"windowCount":windows,"processCount":processes,"instanceIds":ids,
                    "sharedProcess":shared,"assurance":"native-process-bound-advertised-id","zeroWindows":windows==0})})
            .collect()
    }
    pub fn exact_process(&mut self, app: &str) -> Result<&Process> {
        self.prune();
        let matches = self
            .processes
            .values()
            .filter(|process| process.apps.contains(app))
            .collect::<Vec<_>>();
        if matches.len() != 1 || matches[0].apps.len() != 1 {
            return Err("Application ownership is ambiguous or no longer running".into());
        }
        Ok(matches[0])
    }
}
