use super::*;

impl Fixture {
    fn ipc(&self, method: &str, values: &[&str]) -> Result<String> {
        let mut args = vec![
            "-p",
            self.qml.to_str().ok_or("Invalid fixture QML")?,
            "ipc",
            "call",
            "batchAudit",
            method,
        ];
        args.extend_from_slice(values);
        call("quickshell", &args, &self.envs)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn window(&self) -> Result<Option<Value>> {
        let tree: Value =
            serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], &self.envs)?)?;
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        Ok(found
            .into_iter()
            .find(|node| {
                node["app_id"] == "org.quickshell"
                    && node["name"]
                        .as_str()
                        .is_some_and(|name| name.starts_with("Files"))
            })
            .cloned())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        call("wtype", args, &self.envs)?;
        thread::sleep(Duration::from_millis(120));
        Ok(())
    }
    pub(super) fn click(&self, name: &str, children: &mut Children, pointer: usize) -> Result<()> {
        let box_value: Value = wait("dialog geometry", || {
            let value: Value = serde_json::from_str(&self.ipc("geometry", &[name])?)?;
            Ok((!value.is_null()).then_some(value))
        })?;
        require(box_value["visible"] == true, "Batch control not visible")?;
        let native = self.window()?.ok_or("Files window missing")?;
        let rect = &native["rect"];
        let coordinate = |axis: &str, extent: &str| -> Result<String> {
            let origin = rect[axis].as_f64().ok_or("Native origin missing")?;
            let offset = box_value[axis].as_f64().ok_or("Control origin missing")?;
            let size = box_value[extent]
                .as_f64()
                .ok_or("Control dimension missing")?;
            Ok(((origin + offset + size / 2.0).round() as i64).to_string())
        };
        let x = coordinate("x", "width")?;
        let y = coordinate("y", "height")?;
        call(
            "swaymsg",
            &["seat", "seat0", "cursor", "set", &x, &y],
            &self.envs,
        )?;
        let input = children.0[pointer]
            .stdin
            .as_mut()
            .ok_or("Pointer input missing")?;
        input.write_all(b"m 0.5 0.5\np\nr\n")?;
        input.flush()?;
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
    pub(super) fn field(
        &self,
        name: &str,
        value: &str,
        children: &mut Children,
        pointer: usize,
    ) -> Result<()> {
        self.click(name, children, pointer)?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[value])
    }
    pub(super) fn open_batch(&self) -> Result<()> {
        wait("Files ready", || {
            Ok((self.state()?["ready"] == true).then_some(()))
        })?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        wait("two selected files", || {
            Ok(self.state()?["selection"]
                .as_array()
                .is_some_and(|rows| rows.len() == 2)
                .then_some(()))
        })?;
        self.key(&["-k", "F2"])?;
        wait("batch rename open", || {
            Ok((self.state()?["open"] == true).then_some(()))
        })
    }
    pub(super) fn preview(&self, children: &mut Children, pointer: usize) -> Result<()> {
        let previous = self.state()?["reply"]["id"].as_i64().unwrap_or(0);
        self.click("batch-rename-preview-button", children, pointer)?;
        wait("rename preview reply", || {
            let state = self.state()?;
            Ok((state["reply"]["action"] == "rename-preview"
                && state["reply"]["id"].as_i64().unwrap_or(0) > previous
                && state["error"].as_str().is_some_and(str::is_empty))
            .then_some(()))
        })
    }
}
