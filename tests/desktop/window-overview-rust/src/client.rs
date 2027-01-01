use super::*;
fn find_node(node: &Value, predicate: &impl Fn(&Value) -> bool) -> Option<Value> {
    if predicate(node) {
        return Some(node.clone());
    }
    children(node).find_map(|child| find_node(child, predicate))
}
fn children(node: &Value) -> impl Iterator<Item = &Value> {
    ["nodes", "floating_nodes"]
        .into_iter()
        .flat_map(|key| node[key].as_array().into_iter().flatten())
}
fn workspace_node(node: &Value, id: i64, current: &str) -> Option<String> {
    let current = if node["type"] == "workspace" {
        node["name"].as_str().unwrap_or(current)
    } else {
        current
    };
    if node["id"].as_i64() == Some(id) {
        return Some(current.to_owned());
    }
    children(node).find_map(|child| workspace_node(child, id, current))
}
impl Fixture {
    pub(super) fn launch(&mut self, program: &Path, args: &[&str], label: &str) -> Result<()> {
        self.processes.push(Managed::launch(
            program,
            args,
            &self.values,
            &self.output.join(label),
        )?);
        Ok(())
    }
    pub(super) fn call(&self, name: &str, args: &[&str]) -> Result<String> {
        let output = Command::new(program("timeout", &self.values)?)
            .arg("5s")
            .arg(program(name, &self.values)?)
            .args(args)
            .env_clear()
            .envs(&self.values)
            .output()?;
        require(
            output.status.success(),
            format!(
                "{name} command failed {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn sway(&self, request: &str) -> Result<()> {
        let reply: Value = serde_json::from_str(&self.call("swaymsg", &["-r", request])?)?;
        require(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            format!("Sway rejected {request}: {reply}"),
        )
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self, app: &str) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| node["app_id"] == app))
    }
    pub(super) fn windows(&self) -> Result<Vec<Value>> {
        let mut found = Vec::new();
        for app in ["overview-source", "overview-bystander"] {
            if let Some(row) = self.window(app)? {
                found.push(row);
            }
        }
        Ok(found)
    }
    pub(super) fn workspace(&self, id: i64) -> Result<Option<String>> {
        Ok(workspace_node(&self.tree()?, id, ""))
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut command = vec![
            "-p",
            self.scene.to_str().ok_or("Scene path invalid")?,
            "ipc",
            "call",
            "overviewTest",
            method,
        ];
        command.extend(args);
        self.call("quickshell", &command)
    }
    pub(super) fn status(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("status", &[])?)?)
    }
    pub(super) fn requests(&self) -> Result<Vec<Value>> {
        json_lines(&self.private.0.join("requests.jsonl"))
    }
    pub(super) fn responses(&self) -> Result<Vec<Value>> {
        json_lines(&self.private.0.join("responses.jsonl"))
    }
    pub(super) fn touch(&self, name: &str) -> Result<()> {
        fs::write(self.private.0.join(name), "")?;
        Ok(())
    }
    pub(super) fn remove(&self, name: &str) -> Result<()> {
        fs::remove_file(self.private.0.join(name))?;
        Ok(())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        while let Some(process) = self.processes.pop() {
            drop(process);
        }
    }
}

#[test]
fn search_tracks_workspace_through_tiled_and_floating_windows() {
    let tree = json!({"nodes":[
        {"type":"workspace","name":"one",
            "nodes":[{"nodes":[{"id":1,"app_id":"repeat"}]}],
            "floating_nodes":[{"id":2,"app_id":"repeat"}]},
        {"type":"workspace","name":"two","floating_nodes":[{"id":3}]}
    ]});
    let first = find_node(&tree, &|node| node["app_id"] == "repeat");
    assert_eq!(first, Some(json!({"id":1,"app_id":"repeat"})));
    assert_eq!(workspace_node(&tree, 2, "").as_deref(), Some("one"));
    assert_eq!(workspace_node(&tree, 3, "").as_deref(), Some("two"));
    assert_eq!(workspace_node(&tree, 4, ""), None);
}
