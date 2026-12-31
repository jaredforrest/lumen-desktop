use super::*;
impl Native {
    pub(super) fn writer_close(&mut self) -> Result<()> {
        self.writer_dirty_edit()?;
        let saved_hash = sha(&self.source)?;
        self.writer_escape(&saved_hash)?;
        self.kill_window()?;
        wait("second captured native close prompts", || {
            Ok((!self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
        })?;
        self.pointer_start()?;
        let x = match self.options.writer_close_outcome.as_str() {
            "cancel" => 861.0,
            "discard" => 787.0,
            _ => 719.0,
        };
        self.pointer_events(x, 511.0, &["p", "r"])?;
        if self.options.writer_close_outcome == "cancel" {
            self.writer_cancel(&saved_hash)?;
        } else {
            self.writer_release(&saved_hash)?;
        }
        Ok(())
    }
    fn writer_dirty_edit(&mut self) -> Result<()> {
        let ui = self.tool("ui_inspect", None)?;
        self.set_fact("uiBeforeClose", ui);
        self.key(&["--", " Unsaved close fixture"])?;
        wait("second edit acknowledged", || {
            let value = self.tool("get_text", None)?;
            Ok(serde_json::to_string(&value)?
                .contains("Unsaved close fixture")
                .then_some(()))
        })?;
        Ok(())
    }
    fn writer_escape(&mut self, saved_hash: &str) -> Result<()> {
        self.kill_window()?;
        let dialog = wait("native close presents dirty-document decision", || {
            let value = self.tool("ui_inspect", None)?;
            Ok(value["dialog"]
                .as_object()
                .is_some_and(|dialog| !dialog.is_empty())
                .then_some(value))
        })?;
        self.set_fact("dirtyCloseDialog", dialog.clone());
        ensure(
            sha(&self.source)? == saved_hash,
            "Close prompt silently overwrote source",
        )?;
        self.screenshot("dirty-close.png")?;
        ensure(
            dialog["dialog"]["dialog"] == "saveChanges",
            "Writer dirty close dialog missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("full-US Escape cancels dirty close", || {
            Ok((self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
        })?;
        ensure(
            self.native()?.is_some() && sha(&self.source)? == saved_hash,
            "Writer Escape lost document",
        )?;
        self.checks
            .push("Physical full-US Escape cancels dirty close without changing source".into());
        Ok(())
    }
    fn writer_cancel(&mut self, saved_hash: &str) -> Result<()> {
        wait("physical Cancel button cancels dirty close", || {
            Ok((self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
        })?;
        ensure(
            self.native()?.is_some()
                && serde_json::to_string(&self.tool("get_text", None)?)?
                    .contains("Unsaved close fixture")
                && sha(&self.source)? == saved_hash,
            "Writer Cancel lost unsaved document",
        )?;
        self.checks.push(
            "Dirty native close presents Save/Discard/Cancel and physical Cancel preserves document and saved source"
                .into());
        Ok(())
    }
    fn writer_release(&mut self, saved_hash: &str) -> Result<()> {
        wait("captured native close releases its document", || {
            if self.native()?.is_none() {
                return Ok(Some(()));
            }
            let info = self.control_command("file.info")?;
            Ok((info["path"] != self.source.display().to_string()).then_some(()))
        })?;
        let persisted = self.inspect()?;
        let persisted_text = serde_json::to_string(&persisted)?;
        if self.options.writer_close_outcome == "discard" {
            ensure(
                sha(&self.source)? == saved_hash
                    && !persisted_text.contains("Unsaved close fixture"),
                "Writer discard changed saved file",
            )?;
        } else {
            ensure(
                sha(&self.source)? != saved_hash
                    && persisted_text.contains("Unsaved close fixture"),
                "Writer save omitted dirty edit",
            )?;
        }
        self.set_fact("closeOutcome",json!({"choice":self.options.writer_close_outcome,"savedSha256":sha(&self.source)?,
                    "tree":self.tree()?}));
        self.set_fact("nativeCloseCompleted", json!(true));
        self.checks.push(format!(
            "Physical {} close releases document with independently validated saved-file outcome",
            self.options.writer_close_outcome
        ));
        Ok(())
    }
}
