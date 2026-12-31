use super::{HashSet, History, Lifecycle, Result, Value, foreign, hash, json, mru, valid_app_id};
impl Lifecycle {
    pub fn capture_record(&self, row: &Value) -> Option<Value> {
        let apps = self.rows();
        let app = apps.iter().find(|app| app["appId"] == row["appId"])?;
        let mut capture = row.clone();
        capture["epoch"] = json!(self.epoch.as_deref()?);
        capture["groupInstances"] = app["instanceIds"].clone();
        Some(capture)
    }
    pub fn source_focus_matches(&self, captured: &Value) -> bool {
        matches!(captured["kind"].as_str(), Some("native" | "none"))
            && *captured == self.current_source_focus
    }
    pub fn source_focus(&self, nodes: &[Value]) -> Value {
        let Some(epoch) = self.epoch.as_deref() else {
            return Value::Null;
        };
        if nodes.iter().any(|node| !node["focused"].is_boolean()) {
            return json!({"kind":"unsupported","epoch":epoch});
        }
        let focused = nodes
            .iter()
            .filter(|node| node["focused"] == true)
            .collect::<Vec<_>>();
        if focused.is_empty() {
            return json!({"kind":"none","epoch":epoch});
        }
        let unsupported = json!({"kind":"unsupported","epoch":epoch});
        let [node] = focused.as_slice() else {
            return unsupported;
        };
        if node["shell"] != "xdg_shell"
            || !node["window"].is_null()
            || !foreign(&node["foreign_toplevel_identifier"])
        {
            return unsupported;
        }
        let (Some(id), Some(pid), Some(app)) = (
            node["id"].as_i64().filter(|id| *id > 0),
            node["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()),
            node["app_id"].as_str().filter(|app| {
                !app.is_empty() && app.len() <= 256 && !app.chars().any(char::is_control)
            }),
        ) else {
            return unsupported;
        };
        let Ok(identity) = crate::source_process_identity(pid) else {
            return unsupported;
        };
        json!({"kind":"native","epoch":epoch,"conId":id,"foreignId":node["foreign_toplevel_identifier"],"appId":app,
                "instanceId":mru::instance(&identity)})
    }
    pub fn native_record(&self, node: &Value) -> Option<Value> {
        if node["shell"] != "xdg_shell"
            || !node["window"].is_null()
            || !foreign(&node["foreign_toplevel_identifier"])
        {
            return None;
        }
        let id = node["id"].as_i64().filter(|id| *id > 0)?;
        let pid = u32::try_from(node["pid"].as_u64()?).ok()?;
        let app = node["app_id"].as_str().filter(|app| valid_app_id(app))?;
        let process = self.processes.get(&pid)?;
        if !process.apps.contains(app)
            || crate::exited(&process.handle)
            || crate::process_identity(pid).ok().as_ref() != Some(&process.identity)
        {
            return None;
        }
        Some(
            json!({"conId":id,"foreignId":node["foreign_toplevel_identifier"],"appId":app,
                    "instanceId":mru::instance(&process.identity)}),
        )
    }
    /// Exact native ordering is usable only when every external surface has a
    /// live witness. Owned shell panels are not external applications.
    pub fn native_coverage_complete(&self, nodes: &[Value]) -> bool {
        nodes.iter().all(|node| {
            if self.native_record(node).is_some() {
                return true;
            }
            let Some(pid) = node["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()) else {
                return false;
            };
            self.shell_owner.as_ref().is_some_and(|owner| {
                owner["pid"].as_u64() == Some(u64::from(pid))
                    && crate::source_process_identity(pid).ok().as_ref() == Some(owner)
            })
        })
    }
    fn groups<'a>(&self, capture: &'a Value) -> Result<&'a [Value]> {
        let obj = capture
            .as_object()
            .filter(|o| {
                o.len() == 6
                    && [
                        "conId",
                        "foreignId",
                        "appId",
                        "instanceId",
                        "epoch",
                        "groupInstances",
                    ]
                    .iter()
                    .all(|key| o.contains_key(*key))
            })
            .ok_or("Invalid native window capture")?;
        if obj["epoch"].as_str() != self.epoch.as_deref() {
            return Err("The compositor session changed".into());
        }
        let groups = obj["groupInstances"]
            .as_array()
            .filter(|groups| !groups.is_empty() && groups.len() <= crate::MAX_PROCESSES)
            .ok_or("Invalid captured process group")?;
        let mut seen = HashSet::new();
        if !groups
            .iter()
            .all(|id| hash(id) && seen.insert(id.as_str().unwrap()))
            || !groups.contains(&capture["instanceId"])
        {
            return Err("Invalid captured process group".into());
        }
        Ok(groups)
    }
    pub fn native_focus_plan(
        &self,
        capture: &Value,
        tree: &Value,
        switch_space: bool,
    ) -> Result<lumen_window_policy::NativePlan> {
        let groups = self.groups(capture)?;
        let nodes = crate::window_nodes(tree)?;
        let records = nodes
            .iter()
            .filter_map(|node| self.native_record(node))
            .collect::<Vec<_>>();
        let mut target = capture.clone();
        target.as_object_mut().unwrap().remove("epoch");
        target.as_object_mut().unwrap().remove("groupInstances");
        History::from_saved(&json!([target.clone()]), &self.records())?;
        if !records.contains(&target) {
            return Err("The captured native window or its process is no longer available".into());
        }
        let unhide = records
            .iter()
            .filter(|row| row["appId"] == target["appId"] && groups.contains(&row["instanceId"]))
            .filter_map(|row| row["conId"].as_i64())
            .collect::<Vec<_>>();
        let plan = lumen_window_policy::native_focus_plan(
            tree,
            target["conId"].as_i64().unwrap(),
            &unhide,
            switch_space,
        )?;
        // Modal redirection remains native protocol policy. Its effective target
        // must also have an independently validated live process and surface.
        self.native_record(&plan.target)
            .ok_or("The modal target has no supported native process witness")?;
        Ok(plan)
    }
}
