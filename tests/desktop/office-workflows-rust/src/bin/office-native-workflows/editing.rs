use super::*;
impl Native {
    pub(super) fn writer_basic(&mut self, before: &str) -> Result<()> {
        let marker = " Native keyboard fixture edit";
        self.key(&["-M", "ctrl", "-k", "End", "-m", "ctrl"])?;
        self.key(&["--", marker])?;
        let live = wait(
            "complete physical text is acknowledged in live document",
            || {
                let value = self.tool("get_text", None)?;
                Ok(serde_json::to_string(&value)?
                    .contains(marker.trim())
                    .then_some(value))
            },
        )?;
        self.set_fact("typedLiveText", live);
        let dirty = wait("physical typing marks live document dirty", || {
            let value = self.control_command("file.info")?;
            Ok((value["dirty"] == true).then_some(value))
        })?;
        ensure(
            sha(&self.source)? == before,
            "Typing changed saved source before explicit Save",
        )?;
        self.set_fact("dirtyLiveDocument", dirty);
        self.set_fact("typedText", json!(marker));
        self.save_physical_edit(
            before,
            marker.trim(),
            "physical Save changes owned source",
            "Saved DOCX lacks physical keyboard edit",
        )?;
        self.checks.push(
            "Physical keyboard edit stays dirty until explicit Save and appears in independently parsed DOCX".into());
        self.reopen_saved()?;
        if !self.options.new_saveas
            && !self.options.picker_ownership
            && !self.options.document_probe
        {
            self.writer_close()?;
        }
        Ok(())
    }
    pub(super) fn sheet_basic(&mut self, before: &str) -> Result<()> {
        let marker = "Native sheet edit";
        self.pointer_start()?;
        self.pointer_events(156.0, 273.0, &["p", "r"])?;
        let cell = wait("physical pointer acknowledges exact C1 cell", || {
            let value = self.control_command("document.inspect")?;
            Ok((value["activeCell"] == "C1").then_some(value))
        })?;
        self.set_fact("cellBeforeEdit", cell);
        self.key(&["--", marker])?;
        self.key(&["-k", "Return"])?;
        let typed = wait("physical spreadsheet cell entry acknowledged", || {
            let value = self.tool("get_cell", Some(json!({"cell":"Summary!C1"})))?;
            Ok(serde_json::to_string(&value)?
                .contains(marker)
                .then_some(value))
        })?;
        self.set_fact("typedCell", typed);
        ensure(
            sha(&self.source)? == before,
            "Sheet source changed before Save",
        )?;
        self.save_physical_edit(
            before,
            marker,
            "physical spreadsheet Save changes source",
            "Saved sheet lacks physical edit",
        )?;
        self.checks.push(
            "Physical cell entry stays unsaved until explicit Save and appears in independently parsed workbook"
                .into());
        self.reopen_saved()
    }
    pub(super) fn slides_basic(&mut self, before: &str) -> Result<()> {
        let marker = " Native slide edit";
        let first = self.tool("inspect_slide", Some(json!({"index":0})))?;
        self.set_fact("slideBeforeEdit", first);
        self.pointer_start()?;
        self.pointer_events(520.0, 320.0, &["p", "r", "p", "r"])?;
        self.key(&["-k", "End"])?;
        self.key(&["--", marker])?;
        let typed = wait("physical presentation text acknowledged", || {
            let value = self.tool("inspect_slide", Some(json!({"index":0})))?;
            Ok(serde_json::to_string(&value)?
                .contains(marker.trim())
                .then_some(value))
        })?;
        self.set_fact("typedSlide", typed);
        ensure(
            sha(&self.source)? == before,
            "Slides source changed before Save",
        )?;
        self.save_physical_edit(
            before,
            marker.trim(),
            "physical presentation Save changes source",
            "Saved slides lack physical edit",
        )?;
        self.checks.push(
            "Physical presentation text edit is acknowledged live and independently parsed after explicit Save".into());
        self.reopen_saved()
    }
    pub(super) fn kill_window(&self) -> Result<()> {
        self.command(
            "swaymsg",
            &[&format!("[con_id={}]", self.window["id"]), "kill"],
        )?;
        Ok(())
    }
}
impl Native {
    fn save_physical_edit(
        &mut self,
        before: &str,
        marker: &str,
        label: &str,
        failure: &str,
    ) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        wait(label, || Ok((sha(&self.source)? != before).then_some(())))?;
        let saved = self.inspect()?;
        ensure(serde_json::to_string(&saved)?.contains(marker), failure)?;
        self.set_fact("savedSha256", json!(sha(&self.source)?));
        self.set_fact("savedDocument", saved);
        Ok(())
    }
}
