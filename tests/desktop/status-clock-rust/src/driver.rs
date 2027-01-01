use super::*;

#[path = "../../fixture-support/controls/interaction.rs"]
mod interaction;
#[path = "../../fixture-support/controls/files_audit.rs"]
mod files_audit;
impl Driver {
    pub(super) fn wait_for(
        &self,
        label: &str,
        mut probe: impl FnMut() -> Result<bool>,
    ) -> Result<()> {
        wait(label, || probe().map(truthy))?;
        Ok(())
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self) -> Result<Value> {
        find_node(&self.tree()?, &|node| {
            node["app_id"] == "org.quickshell" && node["name"] == "Status fixture"
        })
        .cloned()
        .ok_or_else(|| fail("Status window unavailable"))
    }
    pub(super) fn point(&self, name: &str, rx: f64, ry: f64) -> Result<(f64, f64)> {
        let geometry = self.ipc_json("geometry", &[name])?;
        require(!geometry.is_null(), format!("Status item absent: {name}"))?;
        let window = self.window()?;
        let rect = &window["rect"];
        Ok((
            number(rect, "x")? + number(&geometry, "x")? + number(&geometry, "width")? * rx,
            number(rect, "y")?
                + number(&geometry, "y")?
                + number(&geometry, "height")?.min(25.) * ry,
        ))
    }
    pub(super) fn key(&self, words: &[&str]) -> Result<()> {
        self.call("wtype", words)?;
        pause(150);
        Ok(())
    }
}
