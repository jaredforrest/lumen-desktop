use super::*;

impl Fixture<'_> {
    pub(super) fn sway(&self, args: &[&str]) -> Result<Value> {
        let mut parts = vec!["-r"];
        parts.extend_from_slice(args);
        Ok(serde_json::from_str(&call(
            &self.swaymsg,
            &parts,
            &self.values,
        )?)?)
    }
    pub(super) fn ipc(&self, command: &str) -> Result<Value> {
        let reply = self.sway(&[command])?;
        require(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            format!("Sway command {command} failed: {reply}"),
        )?;
        Ok(reply)
    }
    pub(super) fn unavailable(&self, command: &str) -> Result<Value> {
        let output = Command::new("timeout")
            .arg("5s")
            .arg(&self.swaymsg)
            .args(["-r", command])
            .env_clear()
            .envs(&self.values)
            .output()?;
        let reply: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
            fail(format!(
                "Expected unavailable command receipt: {error}; status={} stdout={} stderr={}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ))
        })?;
        require(
            output.status.code() == Some(2)
                && reply.as_array().is_some_and(|rows| {
                    rows.len() == 1
                        && rows[0]["success"] == false
                        && rows[0]["parse_error"] == true
                        && rows[0]["error"] == "Window action is unavailable"
                }),
            format!(
                "Expected exact unavailable refusal for {command}: {} {reply}",
                output.status
            ),
        )?;
        Ok(
            json!({"command":command,"exitCode":output.status.code(),"reply":reply,
                    "stdout":String::from_utf8_lossy(&output.stdout),"stderr":String::from_utf8_lossy(&output.stderr)}),
        )
    }
    pub(super) fn tree(&self) -> Result<Value> {
        self.sway(&["-t", "get_tree"])
    }
    pub(super) fn app(&self, name: &str) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, &|node| node["app_id"] == name))
    }
    pub(super) fn window(&self) -> Result<Option<Value>> {
        self.app(&self.subject_app)
    }
    pub(super) fn required(&self) -> Result<Value> {
        self.window()?
            .ok_or_else(|| fail(format!("Subject {} missing", self.subject_app)))
    }
    pub(super) fn outer_rect(&self) -> Result<Value> {
        frame_rect(&self.required()?)
    }
    pub(super) fn bystander_rect(&self, cid: i64) -> Result<Value> {
        let node = find_node(&self.tree()?, &|node| node["id"].as_i64() == Some(cid))
            .ok_or("Bystander disappeared")?;
        Ok(node["rect"].clone())
    }
    pub(super) fn reset(&self) -> Result<Value> {
        self.ipc(&format!("[con_id={}] floating enable, resize set 400 px 300 px, move absolute position 200 px 200 px",
                self.cid))?;
        thread::sleep(Duration::from_millis(150));
        self.outer_rect()
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        let path = self.options.output.join(name);
        call(
            &self.grim,
            &[
                "-o",
                "HEADLESS-1",
                path.to_str().ok_or("Image path invalid")?,
            ],
            &self.values,
        )?;
        Ok(())
    }
    pub(super) fn at(&self, x: f64, y: f64) -> Result<()> {
        self.ipc(&format!("seat seat0 cursor set {x} {y}"))?;
        Ok(())
    }
    pub(super) fn motion(&mut self, dx: f64, dy: f64) -> Result<()> {
        self.children.send(self.pointer, &format!("m {dx} {dy}"))?;
        self.subscriber.collect(Duration::from_millis(120))
    }
    pub(super) fn button(&mut self, value: &str) -> Result<()> {
        self.children.send(self.pointer, value)?;
        self.subscriber.collect(Duration::from_millis(160))
    }
    pub(super) fn collect(&mut self, millis: u64) -> Result<()> {
        self.subscriber.collect(Duration::from_millis(millis))
    }
    pub(super) fn start(&mut self) -> Result<Value> {
        let rect = self.reset()?;
        fs::write(
            self.options.output.join("window-before.json"),
            serde_json::to_vec_pretty(&self.required()?)?,
        )?;
        self.screenshot("before.png")?;
        self.at(f(&rect, "x")? + 150.0, f(&rect, "y")? + 10.0)?;
        self.button("p")?;
        self.motion(1.0, 1.0)?;
        Ok(rect)
    }
    pub(super) fn to(&mut self, x: f64, y: f64) -> Result<()> {
        self.at(x + 0.2, y + 0.2)?;
        self.motion(-0.2, -0.2)
    }
    pub(super) fn release(&mut self) -> Result<()> {
        self.button("r")?;
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
    pub(super) fn phase(&self, begin: usize, phase: &str) -> bool {
        self.subscriber.has(begin, phase)
    }
    pub(super) fn preview(&self, begin: usize) -> Result<Value> {
        self.subscriber.preview(begin)
    }
    pub(super) fn event_count(&self) -> usize {
        self.subscriber.events.len()
    }
}
