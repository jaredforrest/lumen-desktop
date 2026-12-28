use super::*;

impl Drop for Test {
    fn drop(&mut self) {
        for (pid, start) in &self.paused {
            if stat_start(*pid).is_ok_and(|v| &v == start) {
                unsafe { libc::kill(*pid as i32, libc::SIGCONT) };
            }
        }
    }
}
impl Test {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut cmd = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "previewAudit",
            method,
        ];
        cmd.extend(args);
        self.f.call("quickshell", &cmd)
    }
    pub(super) fn state(&self, surface: &str) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("status", &[surface])?)?)
    }
    pub(super) fn wait_state(
        &self,
        surface: &str,
        label: &str,
        mut predicate: impl FnMut(&Value) -> bool,
    ) -> Result<Value> {
        wait(label, 20, || {
            let v = self.state(surface)?;
            Ok(predicate(&v).then_some(v))
        })
    }
    pub(super) fn call(&self, method: &str, args: &[&str]) -> Result<()> {
        self.ipc(method, args)?;
        Ok(())
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.f.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn focus(&self, title: &str) -> Result<Value> {
        let n = find_node(&self.f.tree()?, title).ok_or("window missing")?;
        self.f.call(
            "swaymsg",
            &[
                &format!("[con_id={}]", n["id"].as_i64().ok_or("con id")?),
                "focus",
            ],
        )?;
        Ok(n)
    }
    pub(super) fn check(&mut self, v: &'static str) {
        self.checks.push(v)
    }
}
