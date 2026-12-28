use super::*;
impl Fixture {
    pub(super) fn check_session(&mut self) -> Result<()> {
        self.dialog()?;
        self.waiting()?;
        let cancel = self.must("Cancel", false)?;
        ensure(cancel.role == "push button", "Cancel role")?;
        self.focus(&cancel.reference)?;
        self.keys(&["-k", "Return"])?;
        check("keyboard cancels waiting session", || {
            Ok(self.ipc("sessionStatus")?["visible"] == false)
        })?;
        let status = self.ipc("sessionStatus")?;
        ensure(
            status["commands"]
                .as_array()
                .is_some_and(|a| a.last().is_some_and(|v| v["action"] == "session_cancel"))
                && status["finalActions"] == 0,
            "Session cancelled without host action",
        )?;
        Ok(())
    }
    fn dialog(&mut self) -> Result<()> {
        self.ipc("sessionShow")?;
        let dialog = self.must("Restart confirmation", false)?;
        ensure(
            dialog.role == "dialog"
                && dialog.description.contains("Fixture editor")
                && dialog.description.contains("Cancel"),
            "Session dialog context",
        )?;
        let names = self.subtree_names(&dialog.reference)?;
        ensure(
            names.iter().position(|s| s == "Cancel") < names.iter().position(|s| s == "Waiting…"),
            "Session read order",
        )?;
        self.tree_artifact("session-controls-tree.json")?;
        Ok(())
    }
    fn waiting(&mut self) -> Result<()> {
        let waiting = self.must("Waiting…", false)?;
        ensure(
            !waiting.enabled && !waiting.sensitive,
            "Waiting action enabled",
        )?;
        let _ = self.disabled_action(&waiting.reference)?;
        ensure(
            self.ipc("sessionStatus")?["finalActions"] == 0,
            "Waiting action executed",
        )?;
        Ok(())
    }
}
