use super::*;
impl Driver {
    pub(super) fn release_capture(&mut self, checks: Vec<String>) -> Result<()> {
        self.resolution()?;
        self.studio()?;
        self.views()?;
        self.quicklook()?;
        self.utilities()?;
        self.preferences()?;
        self.launcher()?;
        self.queries()?;
        self.review_preferences()?;
        self.review_application_capture("codex", "LUMEN_REVIEW_CODEX_BIN")?;
        self.review_application_capture("chatgpt", "LUMEN_REVIEW_BROWSER_BIN")?;
        self.review_application_capture("emoji", "LUMEN_REVIEW_EMOJI_BIN")?;
        save_json(
            &self.run.join("release-capture.json"),
            &json!({"purpose":"Release presentation screenshots of prepared desktop in an isolated session",
                    "priorWorkflowChecks":checks,"accountData":"Synthetic; no personal accounts or devices available"}),
        )?;
        Ok(())
    }

    fn review_preferences(&self) -> Result<()> {
        self.calendar()?;
        self.stack()?;
        self.expand()?;
        self.groups()?;
        self.accessibility()?;
        self.scales()?;
        Ok(())
    }
}
