use super::*;
impl Native {
    pub(super) fn reopen_saved(&mut self) -> Result<()> {
        let saved_hash = sha(&self.source)?;
        let saved_facts = self.inspect()?;
        let before_live = live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            &self.options.app,
        )?;
        self.set_fact("beforeReopen", before_live.clone());
        self.detach_and_open()?;
        let after_live = live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            &self.options.app,
        )?;
        self.set_fact("afterReopen", after_live.clone());
        let diff = formats::differences(&before_live, &after_live);
        self.set_fact("nativeReopenDifferences", json!(diff));
        if !diff.is_empty() {
            save(
                &self.out("reopen-differences.json"),
                &json!({"before":before_live,"after":after_live,"differences":diff}),
            )?;
        }
        ensure(
            diff.is_empty(),
            "Native reopened document differs from saved live content",
        )?;
        ensure(
            sha(&self.source)? == saved_hash && self.inspect()? == saved_facts,
            "Reopen modified saved file",
        )?;
        self.screenshot("reopened.png")?;
        self.checks.push("Native app clears then reopens exact saved file; full text/structured provider projection \
            and independent file facts agree".into());
        Ok(())
    }
    pub(super) fn pointer_start(&mut self) -> Result<()> {
        if self.pointer.is_none() {
            let tool = self.options.pointer_tool.display().to_string();
            self.pointer =
                Some(self.launch(&tool, &["pointer", "move", "0", "0"], "pointer", true)?);
        }
        Ok(())
    }
    fn detach_and_open(&mut self) -> Result<()> {
        let new_tool = match self.options.app.as_str() {
            "writer" => "new_document",
            "sheet" => "new_workbook",
            _ => "new_presentation",
        };
        self.tool(new_tool, None)?;
        let inspect = if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        };
        let cleared = self.control_command(inspect)?;
        ensure(
            cleared["path"] != self.source.display().to_string(),
            "New document did not detach saved document",
        )?;
        let open_tool = match self.options.app.as_str() {
            "writer" => "open_document",
            "sheet" => "open_workbook",
            _ => "open_presentation",
        };
        self.tool(open_tool, Some(json!({"path":self.source})))?;
        wait("GUI reopens exact saved path cleanly", || {
            let value = self
                .control
                .as_mut()
                .ok_or("Control unavailable")?
                .command(&self.options.app, inspect, None)?;
            Ok(
                (value["path"] == self.source.display().to_string() && value["dirty"] != true)
                    .then_some(value),
            )
        })?;
        Ok(())
    }
}
