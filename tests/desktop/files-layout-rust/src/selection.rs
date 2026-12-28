use super::*;

impl SelectionFixture {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut parts = vec![
            "-p",
            self.0.qml.to_str().ok_or("Invalid QML path")?,
            "ipc",
            "call",
            "selectionAudit",
            method,
        ];
        parts.extend_from_slice(args);
        call("quickshell", &parts, &self.0.envs)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn geometry(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("geometry", &[])?)?)
    }
    pub(super) fn wait(&self, label: &str, predicate: impl Fn(&Value) -> bool) -> Result<Value> {
        let result = wait(label, || {
            Ok(self.state().ok().filter(|value| predicate(value)))
        });
        if result.is_err() {
            if let Ok(value) = self.ipc("trace", &[]) {
                let _ = fs::write(self.0.out.join("failed-selection-trace.json"), value);
            }
            if let Ok(value) = self.state() {
                let _ = fs::write(
                    self.0.out.join("failed-state.json"),
                    serde_json::to_vec_pretty(&value)?,
                );
            }
            if let Ok(value) = self.geometry() {
                let _ = fs::write(
                    self.0.out.join("failed-geometry.json"),
                    serde_json::to_vec_pretty(&value)?,
                );
            }
            if let Ok(value) = call("swaymsg", &["-r", "-t", "get_tree"], &self.0.envs) {
                let _ = fs::write(self.0.out.join("failed-tree.json"), value);
            }
            let _ = self.0.screenshot("failure.png");
        }
        result
    }
    pub(super) fn box_geometry(&self) -> Result<Value> {
        wait("selection gutter geometry", || {
            Ok(self.geometry().ok().filter(|value| !value.is_null()))
        })
    }
    pub(super) fn point(
        &self,
        position: &Value,
        children: &mut Children,
        pointer: usize,
    ) -> Result<()> {
        let rect = self.0.window()?["rect"].clone();
        let x = rect["x"].as_f64().ok_or("Files window x missing")?
            + position["x"].as_f64().ok_or("Selection x missing")?;
        let y = rect["y"].as_f64().ok_or("Files window y missing")?
            + position["y"].as_f64().ok_or("Selection y missing")?;
        self.0.move_to(children, pointer, x, y)
    }
    pub(super) fn button(
        &self,
        children: &mut Children,
        pointer: usize,
        action: &str,
    ) -> Result<()> {
        self.0.pointer(children, pointer, action)
    }
    pub(super) fn begin(
        &self,
        box_geometry: &Value,
        children: &mut Children,
        pointer: usize,
    ) -> Result<()> {
        fs::write(
            self.0.out.join("selection-last-begin-trace.json"),
            self.ipc("mark", &[])?,
        )?;
        self.point(&box_geometry["start"], children, pointer)?;
        self.button(children, pointer, "p")?;
        self.wait("selection pending", |v| v["pending"] == true)?;
        self.point(&box_geometry["end"], children, pointer)?;
        self.wait("selection active", |v| v["active"] == true)?;
        Ok(())
    }
    pub(super) fn record(&self, checks: &mut Vec<String>, message: String) -> Result<()> {
        checks.push(message);
        fs::write(
            self.0.out.join("progress.json"),
            serde_json::to_vec_pretty(&json!({"checks":checks}))?,
        )?;
        Ok(())
    }
    pub(super) fn band_state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("bandState", &[])?)?)
    }
}

impl SelectionFixture {
    pub(super) fn tree_node_named(&self, name: &str) -> Result<Option<Value>> {
        let tree: Value =
            serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], &self.0.envs)?)?;
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        Ok(found.into_iter().find(|v| v["name"] == name).cloned())
    }
    pub(super) fn focus_window(&self, node: &Value) -> Result<()> {
        call(
            "swaymsg",
            &[&format!(
                "[con_id={}] focus",
                node["id"].as_i64().ok_or("Window ID missing")?
            )],
            &self.0.envs,
        )?;
        Ok(())
    }
    pub(super) fn drag_active(&self) -> Result<bool> {
        let seats: Value =
            serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_seats"], &self.0.envs)?)?;
        Ok(seats
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["lumen_drag"]["active"] == true)))
    }
}
