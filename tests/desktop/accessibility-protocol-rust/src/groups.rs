use super::*;
impl Fixture {
    pub(super) fn check_groups(&mut self) -> Result<()> {
        let expected = self.select_first()?;
        self.repeat_selection(&expected)?;
        self.press_group()?;
        self.select_second(expected)?;
        let close = self.must("Close window groups", false)?;
        self.focus(&close.reference)?;
        self.keys(&["-k", "Return"])?;
        check("group dialog restores opener focus", || {
            Ok(self.must("Manage window groups", false)?.focused)
        })?;
        self.tree_artifact("owned-controls-tree.json")?;
        self.reopen()?;
        Ok(())
    }
    fn select_first(&mut self) -> Result<Value> {
        self.ipc("groupsShow")?;
        let manage = self.must("Manage window groups", false)?;
        ensure(self.action(&manage.reference)?, "Manage group action")?;
        let select = self.must("Select window group 1", false)?;
        self.focus(&select.reference)?;
        self.keys(&["-k", "Return"])?;
        check("Return dispatches captured group operation", || {
            Ok(!self.group_actions()?.is_empty())
        })?;
        let expected = json!({"action":"window-groups","groupAction":"select","groupId":1,"groupRevision":7,
                "sessionEpoch":"fixture-epoch","id":101,"pid":202});
        ensure(
            self.group_actions()?[0] == expected,
            "First group intent identity",
        )?;
        check("group request completes", || {
            Ok(self.ipc("groupsStatus")?["busy"] == false)
        })?;
        Ok(expected)
    }
    fn repeat_selection(&mut self, expected: &Value) -> Result<()> {
        let select = self.must("Select window group 1", false)?;
        ensure(
            self.action(&select.reference)?,
            "Second group AT-SPI action",
        )?;
        check("AT-SPI dispatches fresh captured group operation", || {
            Ok(self.group_actions()?.len() == 2)
        })?;
        ensure(
            self.group_actions()?[1] == *expected,
            "Second group intent identity",
        )?;
        check("second group request completes", || {
            Ok(self.ipc("groupsStatus")?["busy"] == false)
        })?;
        Ok(())
    }
    fn press_group(&mut self) -> Result<()> {
        let select = self.must("Select window group 1", false)?;
        self.focus(&select.reference)?;
        self.keys(&["-k", "space"])?;
        check("Space press captures first group", || {
            Ok(self.group_actions()?.len() == 3)
        })?;
        check("pressed group operation completes", || {
            Ok(self.ipc("groupsStatus")?["busy"] == false)
        })?;
        Ok(())
    }
    fn select_second(&mut self, expected: Value) -> Result<()> {
        let choice = self.must("Window group", false)?;
        self.focus(&choice.reference)?;
        self.keys(&["-k", "Down"])?;
        let select = self.must("Select window group 2", false)?;
        ensure(self.action(&select.reference)?, "Group 2 AT-SPI action")?;
        check(
            "assistive activation does not reuse prior pressed group",
            || Ok(self.group_actions()?.len() == 4),
        )?;
        let mut expected2 = expected.clone();
        expected2["groupId"] = json!(2);
        ensure(
            self.group_actions()?[3] == expected2,
            "Fresh group identity",
        )?;
        Ok(())
    }
    fn reopen(&mut self) -> Result<()> {
        let manage = self.must("Manage window groups", false)?;
        ensure(self.action(&manage.reference)?, "Reopen group dialog")?;
        check("group dialog initial keyboard focus", || {
            Ok(self.must("Window group", false)?.focused)
        })?;
        self.ipc("groupsClose")?;
        check("hidden Overview closes nested group dialog", || {
            Ok(!self
                .tree()?
                .iter()
                .any(|r| r.showing && r.name == "Window Groups" && r.role == "dialog"))
        })?;
        Ok(())
    }
}
