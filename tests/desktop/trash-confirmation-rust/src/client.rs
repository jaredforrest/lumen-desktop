use super::*;
fn nodes<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, found);
            }
        }
    }
}
impl Fixture {
    pub(super) fn ipc(&self, method: &str, values: &[&str]) -> Result<String> {
        let mut args = vec![
            "-p",
            self.qml.to_str().ok_or("QML path invalid")?,
            "ipc",
            "call",
            "trashAudit",
            method,
        ];
        args.extend_from_slice(values);
        call("quickshell", &args, &self.envs)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn window(&self) -> Result<Option<Value>> {
        self.find_window(|row| {
            row["app_id"] == "org.quickshell"
                && row["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("Files"))
        })
    }
    fn find_window(&self, matches: impl Fn(&Value) -> bool) -> Result<Option<Value>> {
        let tree: Value =
            serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], &self.envs)?)?;
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        Ok(found.into_iter().find(|row| matches(row)).cloned())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        call("wtype", args, &self.envs)?;
        thread::sleep(Duration::from_millis(120));
        Ok(())
    }
    pub(super) fn click(&self, name: &str, children: &mut Children, pointer: usize) -> Result<()> {
        let (x, y) = self.coordinates(name)?;
        call(
            "swaymsg",
            &["seat", "seat0", "cursor", "set", &x, &y],
            &self.envs,
        )?;
        for command in ["m 0.5 0.5", "p", "r"] {
            let stream = children.0[pointer]
                .stdin
                .as_mut()
                .ok_or("Pointer input missing")?;
            stream.write_all(command.as_bytes())?;
            stream.write_all(b"\n")?;
            stream.flush()?;
            thread::sleep(Duration::from_millis(120));
        }
        Ok(())
    }
    pub(super) fn prepare(&self, mode: &str, path: &Path) -> Result<()> {
        self.ipc(
            "prepare",
            &[mode, path.to_str().ok_or("Trash path invalid")?],
        )?;
        Ok(())
    }
}
impl Fixture {
    fn coordinates(&self, name: &str) -> Result<(String, String)> {
        let geometry: Value = serde_json::from_str(&self.ipc("geometry", &[name])?)?;
        require(!geometry.is_null(), "Trash control geometry missing")?;
        let window = self.window()?.ok_or("Files window missing")?;
        let rect = &window["rect"];
        let coordinate = |axis: &str, dimension: &str| -> Result<String> {
            let origin = rect[axis].as_f64().ok_or("Native coordinate missing")?;
            let offset = geometry[axis]
                .as_f64()
                .ok_or("Control coordinate missing")?;
            let size = geometry[dimension]
                .as_f64()
                .ok_or("Control dimension missing")?;
            Ok(((origin + offset + size / 2.0).round() as i64).to_string())
        };
        let x = coordinate("x", "width")?;
        let y = coordinate("y", "height")?;
        Ok((x, y))
    }
}
