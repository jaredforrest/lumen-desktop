use super::*;
impl Fixture {
    pub(super) fn check_widgets(&mut self) -> Result<()> {
        self.widget_order()?;
        self.widget_size()?;
        let remove = self.must("Remove Calendar widget 1", false)?;
        ensure(remove.role == "push button", "Widget remove role")?;
        self.focus(&remove.reference)?;
        ensure(
            self.action(&remove.reference)?,
            "Widget removal AT-SPI action",
        )?;
        check("AT-SPI removes captured widget", || {
            Ok(self
                .ipc("widgetsStatus")?
                .as_array()
                .is_some_and(|a| a.len() == 1 && a[0]["id"] == "clock-two"))
        })?;
        check("removed widget restores meaningful focus", || {
            Ok(self.must("Add Calendar", false)?.focused)
        })?;
        self.tree_artifact("widget-controls-tree.json")?;
        self.ipc("widgetsClose")?;
        Ok(())
    }
    fn widget_order(&mut self) -> Result<()> {
        self.ipc("widgetsShow")?;
        let group = self.must("Calendar widget 1", false)?;
        ensure(
            ["panel", "grouping"].contains(&group.role.as_str()),
            "Widget row group",
        )?;
        let names = self.subtree_names(&group.reference)?;
        let expected = [
            "Size for Calendar widget 1",
            "Display for Calendar widget 1",
            "Calendar layout for Calendar widget 1",
            "Remove Calendar widget 1",
        ];
        ensure(
            names
                .iter()
                .filter(|s| expected.contains(&s.as_str()))
                .map(String::as_str)
                .collect::<Vec<_>>()
                == expected,
            "Widget child order",
        )?;
        ensure(
            self.must("Add Calendar", false)?.role == "push button",
            "Widget add button",
        )?;
        Ok(())
    }
    fn widget_size(&mut self) -> Result<()> {
        let size = self.must("Size for Calendar widget 1", false)?;
        ensure(size.role == "combo box", "Widget size role")?;
        self.focus(&size.reference)?;
        self.keys(&["-k", "Down"])?;
        check("actual widget choice via keyboard", || {
            Ok(self.ipc("widgetsStatus")?[0]["size"] == "medium")
        })?;
        self.keys(&["-k", "Tab"])?;
        check("widget keyboard order", || {
            Ok(self.must("Display for Calendar widget 1", false)?.focused)
        })?;
        Ok(())
    }
}
