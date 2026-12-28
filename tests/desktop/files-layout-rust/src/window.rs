use super::*;

impl Fixture {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut values = vec![
            "-p",
            self.qml.to_str().ok_or("Invalid QML path")?,
            "ipc",
            "call",
            "filesAudit",
            method,
        ];
        values.extend_from_slice(args);
        call("quickshell", &values, &self.envs)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn window(&self) -> Result<Value> {
        let tree: Value =
            serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], &self.envs)?)?;
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        found
            .into_iter()
            .find(|v| {
                v["app_id"] == "org.quickshell"
                    && v["name"].as_str().is_some_and(|s| s.starts_with("Files"))
            })
            .cloned()
            .ok_or_else(|| fail("Files window missing"))
    }
    pub(super) fn point(&self, name: &str, rx: f64, ry: f64) -> Result<(f64, f64)> {
        let g: Value = serde_json::from_str(&self.ipc("geometry", &[name])?)?;
        require(!g.is_null(), &format!("Control {name} missing"))?;
        let rect = self.window()?["rect"].clone();
        let number = |v: &Value, k: &str| -> Result<f64> {
            v[k].as_f64().ok_or_else(|| fail(format!("Missing {k}")))
        };
        Ok((
            number(&rect, "x")? + number(&g, "x")? + number(&g, "width")? * rx,
            number(&rect, "y")? + number(&g, "y")? + number(&g, "height")?.min(25.0) * ry,
        ))
    }
    pub(super) fn move_to(
        &self,
        children: &mut Children,
        pointer: usize,
        x: f64,
        y: f64,
    ) -> Result<()> {
        call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &format!("{:.0}", x),
                &format!("{:.0}", y),
            ],
            &self.envs,
        )?;
        self.pointer(children, pointer, "m 0.5 0.5")
    }
    pub(super) fn pointer(
        &self,
        children: &mut Children,
        pointer: usize,
        action: &str,
    ) -> Result<()> {
        let stream = children.0[pointer]
            .stdin
            .as_mut()
            .ok_or("Pointer stdin missing")?;
        writeln!(stream, "{action}")?;
        stream.flush()?;
        thread::sleep(Duration::from_millis(120));
        Ok(())
    }
    pub(super) fn click(
        &self,
        children: &mut Children,
        pointer: usize,
        pos: (f64, f64),
    ) -> Result<()> {
        self.move_to(children, pointer, pos.0, pos.1)?;
        self.pointer(children, pointer, "p")?;
        self.pointer(children, pointer, "r")
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        call("wtype", args, &self.envs)?;
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
    pub(super) fn drag(
        &self,
        children: &mut Children,
        pointer: usize,
        pos: (f64, f64),
        dx: f64,
        dy: f64,
        cancel: bool,
    ) -> Result<()> {
        self.move_to(children, pointer, pos.0, pos.1)?;
        self.pointer(children, pointer, "p")?;
        for _ in 0..8 {
            self.pointer(children, pointer, &format!("m {} {}", dx / 8.0, dy / 8.0))?;
        }
        if cancel {
            let mut snapshots = vec![self.state()?];
            self.key(&["-k", "Escape"])?;
            snapshots.push(self.state()?);
            self.pointer(children, pointer, "m 8 0")?;
            snapshots.push(self.state()?);
            fs::write(
                self.out.join("cancellation-state.json"),
                serde_json::to_vec_pretty(&snapshots)?,
            )?;
        }
        self.pointer(children, pointer, "r")
    }
    pub(super) fn invariant(&self) -> Result<Value> {
        let state = self.state()?;
        let first = &self.folders["First"];
        require(
            state["path"] == *first
                && state["selection"] == json!([format!("{first}/selected.txt")])
                && state["activeId"] == "first",
            &format!("Files identity changed: {state}"),
        )?;
        Ok(state)
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        call(
            "grim",
            &[self
                .out
                .join(name)
                .to_str()
                .ok_or("Screenshot path invalid")?],
            &self.envs,
        )?;
        Ok(())
    }
    pub(super) fn resize(&self, id: &Value, width: i64, height: i64) -> Result<()> {
        call(
            "swaymsg",
            &[
                &format!("[con_id={}]", id.as_i64().ok_or("Window ID missing")?),
                "resize",
                "set",
                "width",
                &width.to_string(),
                "px",
                "height",
                &height.to_string(),
                "px",
            ],
            &self.envs,
        )?;
        Ok(())
    }
}
