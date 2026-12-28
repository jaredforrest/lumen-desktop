use super::*;
impl Fixture {
    pub(super) fn run_results(&mut self) -> Result<()> {
        self.search()?;
        self.launch_result()?;
        self.remove_result()?;
        self.remaining()?;
        self.ipc("resultsSetup")?;
        thread::sleep(Duration::from_millis(300));
        self.ipc("resultsGrid")?;
        let grid_alpha = self.must("Fixture Alpha", true)?;
        ensure(grid_alpha.role == "push button", "Grid result role")?;
        self.focus(&grid_alpha.reference)?;
        self.keys(&["-k", "space"])?;
        check("grid keyboard action targets captured app once", || {
            Ok(self.ipc("resultsStatus")?["launches"]
                == json!(["fixture.alpha", "fixture.beta", "fixture.alpha"]))
        })?;
        Ok(())
    }

    fn search(&mut self) -> Result<()> {
        self.ipc("resultsSetup")?;
        check("visible launcher results fixture", || {
            Ok(self.ipc("resultsStatus")?["visible"] == true)
        })?;
        thread::sleep(Duration::from_millis(300));
        let query = self.must(
            "Search applications, files, actions and clipboard history",
            false,
        )?;
        self.focus(&query.reference)?;
        self.edit(&query.reference, "Fixture")?;
        save(
            &self.output("results-state.json"),
            &self.ipc("resultsStatus")?,
        )?;
        let initial = self.named("Fixture Alpha", false)?;
        save(
            &self.output("result-row-protocol.json"),
            &initial.as_ref().map(Row::json).unwrap_or(Value::Null),
        )?;
        Ok(())
    }
    fn launch_result(&mut self) -> Result<()> {
        let alpha = self.must("Fixture Alpha", true)?;
        ensure(
            alpha.role == "push button" && alpha.description == "Synthetic app",
            "Result row protocol",
        )?;
        self.focus(&alpha.reference)?;
        self.keys(&["-k", "Return"])?;
        check("Return launches captured app once", || {
            Ok(self.ipc("resultsStatus")?["launches"] == json!(["fixture.alpha"]))
        })?;
        self.stale_action(&alpha.reference)?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.ipc("resultsStatus")?["launches"] == json!(["fixture.alpha"]),
            "Stale result launched bystander",
        )?;
        Ok(())
    }
    fn remove_result(&mut self) -> Result<()> {
        self.ipc("resultsSetup")?;
        thread::sleep(Duration::from_millis(300));
        let query = self.must(
            "Search applications, files, actions and clipboard history",
            false,
        )?;
        self.edit(&query.reference, "Fixture")?;
        let old_alpha = self.must("Fixture Alpha", true)?;
        self.focus(&old_alpha.reference)?;
        self.ipc("resultsRemove")?;
        check("selected app result removed", || {
            Ok(self.ipc("resultsStatus")?["results"] == json!(["fixture.beta"]))
        })?;
        self.stale_action(&old_alpha.reference)?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.ipc("resultsStatus")?["launches"] == json!(["fixture.alpha"]),
            "Removed result launched bystander",
        )?;
        Ok(())
    }
    fn remaining(&mut self) -> Result<()> {
        let beta = self.must("Fixture Beta", true)?;
        ensure(self.action(&beta.reference)?, "Remaining result AT-SPI")?;
        check("assistive result targets remaining app once", || {
            Ok(self.ipc("resultsStatus")?["launches"] == json!(["fixture.alpha", "fixture.beta"]))
        })?;
        Ok(())
    }
}
