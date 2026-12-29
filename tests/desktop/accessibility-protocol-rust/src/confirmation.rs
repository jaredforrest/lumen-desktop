use super::*;
impl Fixture {
    pub(super) fn check_session(&mut self) -> Result<()> {
        self.dialog()?;
        check("visible Cancel has default focus", || {
            let cancel = self.must("Cancel", true)?;
            Ok(cancel.role == "push button" && cancel.focused && cancel.enabled)
        })?;
        self.keys(&["-k", "Return"])?;
        check("keyboard cancels confirmation", || {
            Ok(self.ipc("sessionStatus")?["visible"] == false)
        })?;
        ensure(
            self.ipc("sessionStatus")?["finalActions"] == 0,
            "Cancel dispatched a session action",
        )?;
        self.confirm_restart()
    }
    fn confirm_restart(&self) -> Result<()> {
        self.ipc("sessionShow")?;
        let restart = self.must("Restart", true)?;
        ensure(
            restart.role == "push button" && restart.enabled && restart.sensitive,
            "Restart action unavailable",
        )?;
        ensure(
            self.ipc("sessionStatus")?["executeActions"] == false,
            "Session action execution must be disabled in the fixture",
        )?;
        ensure(self.action(&restart.reference)?, "Restart action rejected")?;
        check("one simulated confirmation", || {
            let status = self.ipc("sessionStatus")?;
            Ok(status["visible"] == false && status["finalActions"] == 1)
        })
    }
    fn dialog(&mut self) -> Result<()> {
        self.ipc("sessionShow")?;
        let dialog = self.must("Restart confirmation", true)?;
        ensure(
            dialog.role == "dialog"
                && dialog.description == "Confirm or cancel this session action.",
            "Session dialog context",
        )?;
        let names = self.subtree_names(&dialog.reference)?;
        let cancel = names
            .iter()
            .position(|s| s == "Cancel")
            .ok_or("Cancel absent")?;
        let restart = names
            .iter()
            .position(|s| s == "Restart")
            .ok_or("Restart absent")?;
        ensure(cancel < restart, "Session read order")?;
        self.tree_artifact("session-controls-tree.json")
    }
}
