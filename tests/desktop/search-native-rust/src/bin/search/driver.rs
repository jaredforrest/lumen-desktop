use super::*;
impl Drop for Test {
    fn drop(&mut self) {
        if let Ok(rows) = files(&self.f.out.join("providers.jsonl")) {
            for row in rows {
                retire(row);
            }
        }
    }
}
fn retire(row: Value) {
    if let (Some(pid), Some(start)) = (row["pid"].as_u64(), row["start"].as_str()) {
        let Ok(pid) = u32::try_from(pid) else { return };
        let Ok(task) = Process::pin(pid) else { return };
        if stat_start(pid).is_ok_and(|current| current == start) {
            let _ = task.send(libc::SIGKILL);
        }
    }
}
impl Test {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut v = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "fixture",
            method,
        ];
        v.extend(args);
        self.f.call("quickshell", &v)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("status", &[])?)?)
    }
    pub(super) fn rows(&self) -> Result<Vec<Value>> {
        Ok(self.state()?["results"]
            .as_array()
            .ok_or("Results missing")?
            .clone())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.f.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn query(&self, text: &str) -> Result<()> {
        self.key(&["-M", "ctrl", "a", "-m", "ctrl"])?;
        self.key(&[text])
    }
    pub(super) fn settled(&self, text: &str) -> Result<Value> {
        wait(&format!("results {text}"), 12, || {
            let st = self.state()?;
            Ok((st["query"] == text
                && st["searching"] == false
                && st["results"].as_array().is_some_and(|r| !r.is_empty()))
            .then_some(st))
        })
    }
    pub(super) fn logs(&self) -> Result<Vec<Value>> {
        files(&self.f.out.join("transport.jsonl"))
    }
    pub(super) fn opened(&self) -> Result<Vec<Value>> {
        files(&self.f.out.join("opened.jsonl"))
    }
    pub(super) fn response(&self, query: &str) -> Result<bool> {
        Ok(self
            .logs()?
            .iter()
            .any(|r| r["kind"] == "request" && r["data"]["query"] == query))
    }
    pub(super) fn pointer_down(&mut self, text: &str) -> Result<()> {
        let b = wait(&format!("button {text}"), 12, || {
            let v: Value = serde_json::from_str(&self.ipc("button", &[text])?)?;
            Ok(v["enabled"].as_bool().filter(|e| *e).map(|_| v))
        })?;
        let x = round(b["x"].as_f64().ok_or("button x")?);
        let y = round(b["y"].as_f64().ok_or("button y")?);
        self.f.call(
            "swaymsg",
            &["-r", &format!("seat seat0 cursor set {x} {y}")],
        )?;
        self.f.write(self.pointer, "m 0.5 0.5\n")?;
        pause(120);
        self.f.write(self.pointer, "p\n")?;
        pause(120);
        Ok(())
    }
    pub(super) fn pointer_up(&mut self) -> Result<()> {
        self.f.write(self.pointer, "r\n")
    }
    pub(super) fn pointer(&mut self, text: &str) -> Result<()> {
        self.pointer_down(text)?;
        self.pointer_up()
    }
    pub(super) fn reopen(&self) -> Result<()> {
        self.ipc("reopen", &[])?;
        pause(150);
        Ok(())
    }
    pub(super) fn provider(&self) -> Result<Process> {
        let pid = u32::try_from(self.provider_pid()?)?;
        let task = Process::pin(pid)?;
        let start = stat_start(pid)?;
        let recorded = files(&self.f.out.join("providers.jsonl"))?;
        ensure(
            recorded.iter().any(|row| row["pid"] == pid && row["start"] == start),
            "Unknown provider process",
        )?;
        Ok(task)
    }
    pub(super) fn provider_pid(&self) -> Result<i32> {
        Ok(fs::read_to_string(self.f.out.join("provider.pid"))?
            .trim()
            .parse()?)
    }
    pub(super) fn marker(&self, name: &str) -> Result<()> {
        fs::write(self.f.out.join(name), "")?;
        Ok(())
    }
    pub(super) fn unmarker(&self, name: &str) -> Result<()> {
        fs::remove_file(self.f.out.join(name))?;
        Ok(())
    }
    pub(super) fn selected(&self) -> Result<Value> {
        let st = self.state()?;
        let at = st["selected"].as_i64().ok_or("selection index")?;
        ensure(at >= 0, "No selected row")?;
        Ok(st["results"][at as usize].clone())
    }
    pub(super) fn check(&mut self, description: &'static str) {
        self.checks.push(description)
    }
}
