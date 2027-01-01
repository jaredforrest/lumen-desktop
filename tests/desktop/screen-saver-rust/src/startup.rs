use super::*;
impl Driver {
    pub(super) fn start(&mut self) -> Result<()> {
        self.compositor()?;
        self.launch_controls(120000)?;
        self.wait_for("saver window", || Ok(self.window().is_ok()))?;
        self.wait_for("saver permitted", || {
            let state = self.state()?;
            Ok(state["ready"] == true && state["permitted"] == true)
        })?;
        Ok(())
    }
}
#[path = "../../fixture-support/controls/single_output.rs"]
mod single_output;
#[path = "../../fixture-support/controls/physical.rs"]
mod physical;
