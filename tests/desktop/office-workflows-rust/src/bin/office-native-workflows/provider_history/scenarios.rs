use super::*;
impl Native {
    pub(in super::super) fn provider_history(&mut self) -> Result<()> {
        ensure(
            matches!(self.options.app.as_str(), "sheet" | "slides"),
            "Provider history requires workbook or presentation",
        )?;
        self.pointer_start()?;
        let source_hash = sha(&self.source)?;
        let original = self.provider_history_content()?;
        let saved = self.provider_capture(&original, &source_hash)?;
        let edited = self.provider_edit()?;
        self.provider_cancel(&saved, &edited, &source_hash)?;
        self.provider_stale_restore(&source_hash)?;
        let versions = self.provider_restore(&saved, &original, &source_hash)?;
        self.provider_history_open()?;
        self.provider_history_select(&versions[0])?;
        self.provider_history_recovery()?;
        self.provider_history_close()?;
        self.checks.push(
            "The actual provider browser exposes the pre-restore unsaved content with visible decision controls"
                .into());
        self.provider_history_reopen(&original, &source_hash, &saved, &versions[0])?;
        self.set_fact("providerHistoryScope",json!("Physical owned controls and independent native process reopen for \
            the existing disposable corpus. Full embedded payload representation is separately covered by provider \
            unit tests; no external cloud or visual reference parity claim."));
        Ok(())
    }
    fn provider_capture(&mut self, original: &Value, source_hash: &str) -> Result<Value> {
        self.provider_history_open()?;
        self.provider_history_click("Capture version", true, &["p", "r"])?;
        let saved = wait("physically captured provider version", || {
            Ok(self.provider_history_state()?["rows"]
                .as_array()
                .and_then(|rows| rows.first())
                .cloned())
        })?;
        ensure(
            saved["label"] == "Saved version",
            "Physical provider capture label differs",
        )?;
        self.provider_history_same(&original, &source_hash)?;
        self.provider_history_close()?;
        self.checks.push(
            "Actual File menu history route and physical Capture preserve supported working projection and source bytes"
                .into());
        Ok(saved)
    }
    fn provider_edit(&mut self) -> Result<Value> {
        self.provider_history_edit(WORKING)?;
        let edited = self.provider_history_content()?;
        ensure(
            self.control_command("document.inspect")?["dirty"] == true,
            "History working edit must be dirty",
        )?;
        Ok(edited)
    }
    fn provider_cancel(&mut self, saved: &Value, edited: &Value, source_hash: &str) -> Result<()> {
        self.provider_history_open()?;
        self.provider_history_select(&saved)?;
        let preview = self.provider_history_command(
            "file.history",
            json!({"action":"preview","id":saved["id"]}),
        )?;
        ensure(
            self.provider_history_state()?["preview"] == preview["text"],
            "Visible provider preview differs from selected stable version",
        )?;
        self.screenshot("provider-history-selected.png")?;
        self.provider_history_confirm()?;
        self.provider_history_click("Cancel restoration", true, &["p", "r"])?;
        wait("physical provider restore Cancel", || {
            Ok((self.provider_history_state()?["confirm"] == false).then_some(()))
        })?;
        self.provider_history_same(&edited, &source_hash)?;
        self.checks.push(
            "Physical stable-row selection previews the retained version and Cancel preserves unsaved working content"
                .into());
        Ok(())
    }
    fn provider_stale_restore(&mut self, source_hash: &str) -> Result<()> {
        self.provider_history_confirm()?;
        self.provider_history_click("Restore Version", true, &["p"])?;
        self.provider_history_edit(LATER)?;
        let newer = self.provider_history_content()?;
        wait("stale provider owner removes held restore action", || {
            Ok(self
                .a11y
                .as_ref()
                .ok_or("Private accessibility unavailable")?
                .find(self.pid as u32, "Restore Version", true)?
                .is_none()
                .then_some(()))
        })?;
        self.provider_history_release()?;
        self.provider_history_same(&newer, &source_hash)?;
        self.provider_history_close()?;
        self.checks.push(
            "Held physical Restore cannot dispatch after the captured provider revision changes"
                .into(),
        );
        Ok(())
    }
    fn provider_restore(
        &mut self,
        saved: &Value,
        original: &Value,
        source_hash: &str,
    ) -> Result<Value> {
        self.provider_history_open()?;
        self.provider_history_select(&saved)?;
        self.provider_history_confirm()?;
        self.provider_history_click("Restore Version", true, &["p", "r"])?;
        wait("explicit physical provider Restore completes", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.provider_history_same(&original, &source_hash)?;
        ensure(
            self.control_command("document.inspect")?["dirty"] == true,
            "Restored provider state must remain unsaved",
        )?;
        let versions =
            self.provider_history_command("file.history", json!({"action":"list"}))?["versions"]
                .clone();
        ensure(
            versions[0]["label"] == "Before restore",
            "Provider Before restore snapshot missing",
        )?;
        self.checks.push("Fresh physical Restore replaces captured working content, preserves source and publishes \
            Before restore recovery".into());
        Ok(versions)
    }
}
