use super::*;
impl Native {
    pub(in super::super) fn history(&mut self) -> Result<()> {
        self.pointer_start()?;
        let source_hash = sha(&self.source)?;
        let original = self.history_content()?;
        let saved = self.capture_snapshot(&original, &source_hash)?;
        let edited = self.unsaved_edit()?;
        self.cancel_restore(&saved, &edited, &source_hash)?;
        self.stale_restore(&source_hash)?;
        let versions = self.restore_snapshot(&saved, &original, &source_hash)?;
        self.history_open()?;
        self.history_select(&versions[0])?;
        self.history_recovery_preview()?;
        self.history_close()?;
        self.checks.push(
            "The actual version browser exposes complete pre-restore recovery content with visible decision controls"
                .into());
        self.history_process_reopen(&original, &source_hash, &saved, &versions[0])?;
        self.set_fact("historyScope", json!("Actual owned controls and independent native process reopen; no external \
            application, cloud or visual reference parity claim"));
        Ok(())
    }
    fn capture_snapshot(&mut self, original: &Value, source_hash: &str) -> Result<Value> {
        self.history_open()?;
        self.history_click("Capture version", true, &["p", "r"])?;
        let saved = wait("physically captured stable version", || {
            Ok(self.history_state()?["rows"]
                .as_array()
                .and_then(|rows| rows.first())
                .cloned())
        })?;
        ensure(
            saved["label"] == "Saved version",
            "Physical capture label differs",
        )?;
        self.history_same(&original, &source_hash)?;
        self.history_close()?;
        self.checks.push(
            "Actual Info history route and physical Capture preserve complete working projection and original source"
                .into());
        Ok(saved)
    }
    fn unsaved_edit(&mut self) -> Result<Value> {
        self.history_command("caret.docEnd", json!({}))?;
        self.history_command(
            "text.insert",
            json!({"text":" Newer unsaved history working marker"}),
        )?;
        let edited = self.history_content()?;
        ensure(
            self.control_command("file.info")?["dirty"] == true,
            "History working edit must be dirty",
        )?;
        Ok(edited)
    }
    fn cancel_restore(&mut self, saved: &Value, edited: &Value, source_hash: &str) -> Result<()> {
        self.history_open()?;
        self.history_select(&saved)?;
        let preview =
            self.history_command("file.history", json!({"action":"preview","id":saved["id"]}))?;
        ensure(
            self.history_state()?["preview"] == preview["text"],
            "Actual preview differs from selected stable version",
        )?;
        self.screenshot("history-selected.png")?;
        self.history_confirm()?;
        self.history_click("Cancel restoration", true, &["p", "r"])?;
        wait("physical restoration Cancel", || {
            Ok((self.history_state()?["confirm"] == false).then_some(()))
        })?;
        self.history_same(&edited, &source_hash)?;
        self.checks.push(
            "Physical stable-row selection previews content and Cancel preserves complete unsaved working document"
                .into());
        Ok(())
    }
    fn stale_restore(&mut self, source_hash: &str) -> Result<()> {
        self.history_confirm()?;
        self.history_click("Restore Version", true, &["p"])?;
        self.history_command(
            "text.insert",
            json!({"text":" Revision after held restore"}),
        )?;
        let newer = self.history_content()?;
        wait("stale owner removes held restore action", || {
            Ok(self
                .a11y
                .as_ref()
                .ok_or("Accessibility unavailable")?
                .find(self.pid as u32, "Restore Version", true)?
                .is_none()
                .then_some(()))
        })?;
        self.history_release_pointer()?;
        self.history_same(&newer, &source_hash)?;
        self.history_close()?;
        self.checks.push(
            "Held physical Restore cannot dispatch after captured document revision changes".into(),
        );
        Ok(())
    }
    fn restore_snapshot(
        &mut self,
        saved: &Value,
        original: &Value,
        source_hash: &str,
    ) -> Result<Value> {
        self.history_open()?;
        self.history_select(&saved)?;
        self.history_confirm()?;
        self.history_click("Restore Version", true, &["p", "r"])?;
        wait("explicit physical Restore completes", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.history_same(&original, &source_hash)?;
        ensure(
            self.control_command("file.info")?["dirty"] == true,
            "Restored working content must remain dirty",
        )?;
        let versions =
            self.history_command("file.history", json!({"action":"list"}))?["versions"].clone();
        ensure(
            versions[0]["label"] == "Before restore",
            "Pre-restore recovery missing",
        )?;
        self.checks.push("Fresh physical Restore replaces only captured working content, preserves saved source and \
            creates Before restore recovery".into());
        Ok(versions)
    }
    pub(super) fn history_recovery_preview(&mut self) -> Result<()> {
        let state = self.history_state()?;
        let preview = state["preview"].as_str().ok_or("Recovery preview")?;
        ensure(
            preview.contains("Newer unsaved history working marker")
                && preview.contains("Revision after held restore"),
            "Recovery preview lost captured unsaved content",
        )
    }
}
