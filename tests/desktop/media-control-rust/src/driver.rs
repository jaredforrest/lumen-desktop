use super::*;

#[path = "../../fixture-support/controls/interaction.rs"]
mod interaction;
#[path = "../../fixture-support/controls/wait.rs"]
mod wait;

impl Driver {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut words = vec![
            "-p",
            self.qml.to_str().ok_or("Non-UTF8 QML path")?,
            "ipc",
            "call",
            "mediaAudit",
            method,
        ];
        words.extend_from_slice(args);
        self.call("quickshell", &words)
    }
    pub(super) fn point(&self, name: &str, rx: f64) -> Result<(f64, f64)> {
        let geometry = self.ipc_json("geometry", &[name])?;
        require(!geometry.is_null(), format!("Media control absent: {name}"))?;
        Ok((
            number(&geometry, "x")? + number(&geometry, "width")? * rx,
            number(&geometry, "y")? + number(&geometry, "height")? / 2.,
        ))
    }
    pub(super) fn click_name(&mut self, name: &str, rx: f64) -> Result<()> {
        self.click(self.point(name, rx)?)
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        pause(120);
        Ok(())
    }
}
