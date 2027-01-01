use super::*;
#[path = "../../fixture-support/controls/process.rs"]
mod process;

impl Driver {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut words = vec![
            "-p",
            self.fixture.to_str().ok_or("Non-UTF8 fixture path")?,
            "ipc",
            "call",
            "popoverAudit",
            method,
        ];
        words.extend_from_slice(args);
        self.call("quickshell", &words)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn wait_for(
        &self,
        label: &str,
        mut probe: impl FnMut() -> Result<bool>,
    ) -> Result<()> {
        wait(label, || probe().map(|value| value.then_some(())))?;
        Ok(())
    }
}
