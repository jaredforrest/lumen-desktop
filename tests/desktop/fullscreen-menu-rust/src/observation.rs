use super::*;

impl Fixture {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut argv = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "fullscreenMenuAudit",
            method,
        ];
        argv.extend(args);
        self.call("quickshell", &argv)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("state", &[])?)?)
    }
    pub(super) fn row(&self, name: &str) -> Result<Value> {
        self.state()?["bars"]
            .as_array()
            .ok_or_else(|| fail("No bars"))?
            .iter()
            .find(|row| row["output"] == name)
            .cloned()
            .ok_or_else(|| fail(format!("Missing output {name}")))
    }
    pub(super) fn observed(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.call(
            "quickshell",
            &[
                "-p",
                self.client.to_str().ok_or("Client path")?,
                "ipc",
                "call",
                "client",
                "state",
            ],
        )?)?)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn outputs(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_outputs"])?,
        )?)
    }
    pub(super) fn native(&self) -> Result<Value> {
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        all.into_iter()
            .find(|node| node["name"] == "Fullscreen Input Probe")
            .cloned()
            .ok_or_else(|| fail("Missing native client"))
    }
}
