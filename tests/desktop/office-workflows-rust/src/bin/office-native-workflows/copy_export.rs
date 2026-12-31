use super::*;
#[path = "copy_controls.rs"]
mod copy_controls;
impl Native {
    pub(super) fn copy_export(&mut self) -> Result<()> {
        ensure(
            self.options.app == "writer" && self.chooser.is_some() && self.a11y.is_some(),
            "Private native copy export fixture required",
        )?;
        self.pointer_start()?;
        let format = self.options.copy_export_format.clone();
        let original = sha(&self.source)?;
        let before = self.prepare_copy(&format)?;
        self.copy_open_export(&format)?;
        if format == "docx" {
            return self.docx_copy(&before, &original);
        }
        self.cancel_conversion(&before, &original)?;
        let expected = self.stale_conversion(&original)?;
        self.convert_copy(&expected, &original)?;
        let target = self.cancel_lossy_save(&expected, &original)?;
        self.changed_destination(&target, &expected, &original)?;
        self.confirm_conversion(&target, &original)
    }
    fn prepare_copy(&mut self, format: &str) -> Result<Value> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command("writer", "caret.docEnd", Some(json!({})))?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":"Unsaved copy export ownership marker"})),
            )?;
        if format == "odt" {
            self.control
                .as_mut()
                .ok_or("Control unavailable")?
                .command(
                    "writer",
                    "file.encrypt",
                    Some(json!({"password":"Synthetic conversion protection"})),
                )?;
        }
        let before = self.picker_capture()?;
        ensure(
            before["info"]["dirty"] == true
                && before["info"]["path"] == self.source.display().to_string(),
            "Copy source is not a dirty active document",
        )?;
        Ok(before)
    }
    fn docx_copy(&mut self, before: &Value, original: &str) -> Result<()> {
        let node = self.chooser()?;
        let target = self.out("explicit-document-copy.docx");
        self.picker_choose(&node, &target, false)?;
        wait("document copy publication", || {
            Ok(target.is_file().then_some(()))
        })?;
        self.copy_same(&before, &original)?;
        let parsed = formats::writer(&target)?;
        ensure(
            parsed["paragraphs"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("Unsaved copy export ownership marker"))
                })
            }),
            "DOCX copy omitted unsaved content",
        )?;
        let after = self.picker_capture()?;
        self.set_fact(
            "copyExportOutcome",
            json!({"before":before,"after":after,"output":parsed,"outputSha256":sha(&target)?}),
        );
        self.checks.push("Physical native document-copy export preserves complete active content, path and dirty state"
                .into());
        self.copy_open_export("docx")?;
        let node = self.chooser()?;
        let mismatch = self.out("mismatched-copy.odt");
        self.picker_choose(&node, &mismatch, false)?;
        wait("explicit mismatched export refusal", || {
            Ok(self.app_ui()?["status"]
                .as_str()
                .is_some_and(|text| text.contains("selected filename must end"))
                .then_some(()))
        })?;
        ensure(!mismatch.exists(), "Mismatched suffix published output")?;
        self.copy_same(&before, &original)?;
        self.checks.push(
            "Mismatched DOCX suffix refuses publication and preserves working document".into(),
        );
        Ok(())
    }
    fn cancel_conversion(&mut self, before: &Value, original: &str) -> Result<()> {
        self.copy_warning()?;
        self.screenshot("format-loss-before-consent.png")?;
        self.copy_click("Cancel", &["p", "r"])?;
        wait("conversion Cancel", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.copy_same(&before, &original)?;
        ensure(
            self.owned_choosers()?.is_empty(),
            "Conversion Cancel opened chooser",
        )?;
        self.checks.push(
            "Physical conversion Cancel creates no chooser and preserves unsaved document".into(),
        );
        Ok(())
    }
    fn stale_conversion(&mut self, original: &str) -> Result<Value> {
        self.copy_open_export("odt")?;
        self.copy_warning()?;
        let held = self.copy_click("Continue", &["p"])?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":" Revision while conversion is held"})),
            )?;
        let expected = self.picker_capture()?;
        wait("changed owner retires conversion decision", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.pointer_events(held.0, held.1, &["r"])?;
        self.copy_same(&expected, &original)?;
        ensure(
            self.owned_choosers()?.is_empty(),
            "Held stale Continue opened chooser",
        )?;
        self.checks
            .push("Held Continue cannot dispatch after captured document revision changes".into());
        Ok(expected)
    }
}
