use super::*;

#[path = "../../fixture-support/controls/interaction.rs"]
mod interaction;
#[path = "../../fixture-support/controls/files_audit.rs"]
mod files_audit;
#[path = "../../fixture-support/controls/wait.rs"]
mod wait;
impl Driver {
    pub(super) fn point(
        &self,
        id: &str,
        output: &str,
        name: &str,
        rx: f64,
        ry: f64,
    ) -> Result<(f64, f64)> {
        let geometry = self.ipc_json("geometry", &[id, output, name])?;
        require(
            !geometry.is_null(),
            format!("Widget control absent: {id}/{name}"),
        )?;
        Ok((
            number(&geometry, "x")? + number(&geometry, "width")? * rx,
            number(&geometry, "y")? + number(&geometry, "height")?.min(25.) * ry,
        ))
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        pause(150);
        Ok(())
    }
}
