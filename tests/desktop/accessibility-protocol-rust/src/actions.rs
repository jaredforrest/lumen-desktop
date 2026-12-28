use super::*;
impl Fixture {
    pub(super) fn run_actions(&mut self) -> Result<()> {
        self.notification()?;
        self.stack()?;
        let preview = self.must("Toggle preview", false)?;
        ensure(
            preview.role == "check box" && !preview.checked,
            "Preview initial role/state",
        )?;
        self.toolbar()?;
        self.preview_keys()?;
        ensure(self.action(&preview.reference)?, "Assistive preview toggle")?;
        check("assistive preview toggle", || {
            Ok(self.ipc("actionsStatus")?["preview"] == true)
        })?;
        let grid = self.grid_action()?;
        self.disabled_grid(&grid)?;
        self.dismiss(grid)?;
        Ok(())
    }

    fn notification(&mut self) -> Result<()> {
        self.ipc("actionsShow")?;
        let card = self.must("Fixture, Protocol subject", false)?;
        ensure(card.role == "push button", "Notification card role")?;
        ensure(
            self.action(&card.reference)?,
            "Notification primary AT-SPI action",
        )?;
        check("AT-SPI invokes notification primary action", || {
            Ok(self.ipc("actionsStatus")?["invocations"]
                .as_array()
                .is_some_and(|a| a.len() == 1))
        })?;
        self.focus(&card.reference)?;
        self.keys(&["-k", "Return"])?;
        check("keyboard notification primary action", || {
            Ok(self.ipc("actionsStatus")?["invocations"]
                .as_array()
                .is_some_and(|a| a.len() == 2))
        })?;
        ensure(
            self.ipc("actionsStatus")?["invocations"]
                == json!([{"id":77,"action":"default"},{"id":77,"action":"default"}]),
            "Notification action identity",
        )?;
        Ok(())
    }
    fn stack(&mut self) -> Result<()> {
        self.ipc("actionsStack")?;
        let stack = self.must(
            "Fixture, Protocol subject, 3 notifications. Expand stack",
            false,
        )?;
        ensure(self.action(&stack.reference)?, "Stack expansion AT-SPI")?;
        check("assistive stack expansion", || {
            Ok(self.ipc("actionsStatus")?["expansions"] == 1)
        })?;
        ensure(
            self.ipc("actionsStatus")?["invocations"]
                .as_array()
                .is_some_and(|a| a.len() == 2),
            "Stack invoked primary",
        )?;
        Ok(())
    }
    fn toolbar(&mut self) -> Result<()> {
        let last_filter = self.must("Clipboard", false)?;
        self.focus(&last_filter.reference)?;
        self.keys(&["-k", "Tab"])?;
        check("Tab reaches preview toolbar control", || {
            Ok(self.must("Toggle preview", false)?.focused)
        })?;
        self.keys(&["-k", "Tab"])?;
        check("Tab reaches grid toolbar control", || {
            Ok(self.must("Application grid", false)?.focused)
        })?;
        self.keys(&["-M", "shift", "-k", "Tab", "-m", "shift"])?;
        check("reverse Tab returns to preview", || {
            Ok(self.must("Toggle preview", false)?.focused)
        })?;
        Ok(())
    }
    fn preview_keys(&mut self) -> Result<()> {
        self.keys(&["-k", "space"])?;
        check("Space toggles launcher preview", || {
            Ok(self.ipc("actionsStatus")?["preview"] == true)
        })?;
        check("preview check state through AT-SPI", || {
            Ok(self.must("Toggle preview", false)?.checked)
        })?;
        ensure(
            self.must("Toggle preview", false)?.focused,
            "Preview lost focus",
        )?;
        self.keys(&["-k", "space"])?;
        check("second Space reverses preview", || {
            Ok(self.ipc("actionsStatus")?["preview"] == false)
        })?;
        Ok(())
    }
    fn grid_action(&mut self) -> Result<Row> {
        let grid = self.must("Application grid", false)?;
        ensure(
            grid.role == "check box" && !grid.checked,
            "Grid initial role/state",
        )?;
        ensure(self.action(&grid.reference)?, "Assistive grid action")?;
        check("assistive grid toggle", || {
            Ok(self.ipc("actionsStatus")?["grid"] == true)
        })?;
        check("grid checked state", || {
            Ok(self.must("Application grid", false)?.checked)
        })?;
        Ok(grid)
    }
    fn disabled_grid(&mut self, grid: &Row) -> Result<()> {
        self.ipc("actionsDisableApps")?;
        check("disabled provider disables grid action", || {
            Ok(!self.must("Application grid", false)?.enabled)
        })?;
        let _ = self.disabled_action(&grid.reference)?;
        ensure(
            self.ipc("actionsStatus")?["grid"] == false
                && !self.must("Application grid", false)?.checked,
            "Disabled grid action changed state",
        )?;
        self.tree_artifact("shell-action-controls-tree.json")?;
        self.ipc("actionsEnableApps")?;
        check("restored provider enables grid action", || {
            Ok(self.must("Application grid", false)?.enabled)
        })?;
        Ok(())
    }
}
impl Fixture {
    fn dismiss(&mut self, grid: Row) -> Result<()> {
        self.focus(&grid.reference)?;
        self.keys(&["-k", "Escape"])?;
        check("Escape closes launcher from toolbar focus", || {
            Ok(self.ipc("actionsStatus")?["visible"] == false)
        })?;
        Ok(())
    }
}
