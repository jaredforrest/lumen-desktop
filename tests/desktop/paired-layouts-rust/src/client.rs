use super::*;

impl Fixture<'_> {
    pub(super) fn tree(&self) -> Result<Value> {
        self.query("get_tree")
    }
    pub(super) fn find(&self, cid: i64) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| {
            node["id"].as_i64() == Some(cid)
        }))
    }
    pub(super) fn app(&self, name: &str) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| node["app_id"] == name))
    }
    pub(super) fn required(&self, cid: i64) -> Result<Value> {
        self.find(cid)?
            .ok_or_else(|| fail(format!("Window {cid} missing")))
    }
    pub(super) fn box_rect(&self, cid: i64) -> Result<Value> {
        let node = self.required(cid)?;
        let mut rect = node["rect"].clone();
        let deco = i(&node["deco_rect"], "height")?;
        rect["y"] = json!(i(&rect, "y")? - deco);
        rect["height"] = json!(i(&rect, "height")? + deco);
        Ok(rect)
    }
    pub(super) fn full_parent(&self, cid: i64) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| {
            node["fullscreen_mode"] == 1
                && node["nodes"].as_array().is_some_and(|children| {
                    children
                        .iter()
                        .any(|child| child["id"].as_i64() == Some(cid))
                })
        }))
    }
    pub(super) fn required_parent(&self, cid: i64) -> Result<Value> {
        self.full_parent(cid)?
            .ok_or_else(|| fail(format!("Full-screen pair parent for {cid} missing")))
    }
    pub(super) fn workspace(&self, cid: i64) -> Result<String> {
        workspace_node(&self.tree()?, cid, "")
            .ok_or_else(|| fail(format!("Workspace for {cid} missing")))
    }
    pub(super) fn ratio(&self, cid: i64) -> Result<f64> {
        f(&self.required(cid)?["lumen_pair"], "ratio")
    }
    pub(super) fn at(&self, x: f64, y: f64) -> Result<()> {
        self.yes(&format!("seat seat0 cursor set {x} {y}"))
    }
    pub(super) fn motion(&mut self, dx: f64, dy: f64) -> Result<()> {
        self.children.send(self.pointer, &format!("m {dx} {dy}"))?;
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
    pub(super) fn button(&mut self, value: &str) -> Result<()> {
        self.children.send(self.pointer, value)?;
        thread::sleep(Duration::from_millis(120));
        Ok(())
    }
    pub(super) fn pointer_burst(&mut self, value: &str) -> Result<()> {
        self.children.send_burst(self.pointer, value)
    }
    pub(super) fn begin_divider(&mut self, cid: i64) -> Result<()> {
        let parent = self.required_parent(cid)?;
        let rect = &parent["rect"];
        self.at(
            f64::from(i(rect, "x")? as i32) + f(rect, "width")? * self.ratio(cid)?,
            f64::from(i(rect, "y")? as i32) + 200.0,
        )?;
        self.motion(0.1, 0.0)?;
        self.button("p")
    }
    pub(super) fn snapshot(&self) -> Result<Value> {
        let input = json!({"tree":self.tree()?,"outputs":self.query("get_outputs")?,"epoch":"disposable-pair"});
        let mut child = Command::new(&self.options.state)
            .arg("--snapshot-json")
            .env_clear()
            .envs(&self.values)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or("State stdin missing")?
            .write_all(input.to_string().as_bytes())?;
        let output = child.wait_with_output()?;
        require(
            output.status.success(),
            format!(
                "Rust desktop-state rejected snapshot: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(serde_json::from_slice(&output.stdout)?)
    }
    pub(super) fn screenshot(&self, name: &str, output: Option<&str>) -> Result<()> {
        let path = self.options.output.join(name);
        let path = path.to_str().ok_or("Screenshot path invalid")?;
        if let Some(display) = output {
            call(&self.grim, &["-o", display, path], &self.values)?;
        } else {
            call(&self.grim, &[path], &self.values)?;
        }
        Ok(())
    }
}
