use super::*;
fn find_node(node: &Value, predicate: &impl Fn(&Value) -> bool) -> Option<Value> {
    if predicate(node) {
        return Some(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(found) = find_node(child, predicate) {
                return Some(found);
            }
        }
    }
    None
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
            .arg("10s")
            .arg(program(name, &self.values)?)
            .args(args)
            .env_clear()
            .envs(&self.values)
            .output()?;
        require(
            output.status.success(),
            format!(
                "{name} failed {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
    pub(super) fn theme(&self, mode: &str) -> Result<Value> {
        let output = Command::new(program("timeout", &self.values)?)
            .arg("5s")
            .arg(&self.appearance)
            .args(["--resolve-palette", mode, "blue", "false"])
            .env_clear()
            .envs(&self.values)
            .output()?;
        require(
            output.status.success(),
            format!(
                "Rust appearance resolver failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        let colors: Value = serde_json::from_slice(&output.stdout)?;
        let payload = json!({"font":self.palettes["font"],"palette":colors,
                "preferences":{"mode":mode,"reduceMotion":true}});
        let temp = self.output.join("appearance.tmp");
        fs::write(&temp, serde_json::to_vec(&payload)?)?;
        fs::rename(temp, self.output.join("appearance.json"))?;
        Ok(colors)
    }
    fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self, title: &str) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| {
            node["app_id"] == "org.quickshell" && node["name"] == title && node["visible"] == true
        }))
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut command = vec![
            "-p",
            self.scene.to_str().ok_or("Scene path invalid")?,
            "ipc",
            "call",
            "audit",
            method,
        ];
        command.extend(args);
        self.call("quickshell", &command)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        while let Some(process) = self.processes.pop() {
            drop(process);
        }
    }
}
