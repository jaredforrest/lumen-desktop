use super::*;
impl Driver {
    pub(super) fn start(&mut self) -> Result<()> {
        self.compositor()?;
        self.launch_controls(60000)?;
        self.wait_for("input window", || Ok(self.window().is_ok()))?;
        self.ipc("refresh", &[])?;
        self.wait_for("keyboard row", || {
            let state = self.state()?;
            Ok(state["ready"] == true
                && state["rows"].as_array().is_some_and(|rows| {
                    rows.iter().any(|row| row["identity"]["type"] == "keyboard")
                }))
        })?;
        self.ipc("selectKeyboard", &[])?;
        pause(100);
        Ok(())
    }
}
#[path = "../../fixture-support/controls/single_output.rs"]
mod single_output;
#[path = "../../fixture-support/controls/physical.rs"]
mod physical;
