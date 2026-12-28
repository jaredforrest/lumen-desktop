use super::*;
impl Driver {
    pub(super) fn launcher(&self) -> Result<()> {
        self.ipc("menu", &["Controls"])?;
        thread::sleep(Duration::from_millis(500));
        self.capture("controls.png")?;
        self.ipc("menu", &["Launcher"])?;
        thread::sleep(Duration::from_millis(500));
        self.capture("search.png")?;
        self.key(&["Calendar"])?;
        self.wait_for("Typed launcher search", || {
            Ok(self.ipc_json("searchStatus", &[])?["views"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r.to_string().contains("Calendar"))))
        })?;
        thread::sleep(Duration::from_millis(500));
        self.capture("search-calendar.png")?;
        Ok(())
    }
    pub(super) fn queries(&self) -> Result<()> {
        for (query, filename, has_results) in [
            ("Release", "search-files.png", true),
            ("zzzz-no-such-review-item", "search-empty.png", false),
            ("Open Control Centre", "search-actions.png", true),
        ] {
            self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
            self.key(&[query])?;
            self.wait_for("Typed search result state", || {
                let state = self.ipc_json("searchStatus", &[])?;
                Ok(state["available"] == true
                    && state["searching"] == false
                    && state["views"].as_array().is_some_and(|rows| {
                        rows.iter().any(|r| {
                            r["query"] == query
                                && (r["count"].as_u64().unwrap_or(0) > 0) == has_results
                        })
                    }))
            })?;
            thread::sleep(Duration::from_millis(250));
            self.capture(filename)?;
        }
        self.key(&["-k", "Return"])?;
        self.wait_for("Search action activation", || {
            Ok(self.ipc_json("layout", &[])?[0]["menu"] == "Controls")
        })?;
        self.capture("search-action-open.png")?;
        self.ipc("menu", &[""])?;
        Ok(())
    }
}
