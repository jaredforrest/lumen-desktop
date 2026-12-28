use super::*;
#[path = "destinations.rs"]
mod destinations;
impl Native {
    pub(super) fn picker_ownership(&mut self) -> Result<()> {
        ensure(
            self.chooser.is_some() && self.options.app == "writer",
            "Private writer chooser required",
        )?;
        let original_hash = sha(&self.source)?;
        self.replace_document(&original_hash)?;
        self.change_revision(&original_hash)?;
        self.cancel_stale(&original_hash)?;
        self.stale_open(&original_hash)?;
        self.legitimate_copy(&original_hash)?;
        self.unavailable_folder(&original_hash)?;
        self.ordinary_cancel(&original_hash)?;
        Ok(())
    }
    fn replace_document(&mut self, original_hash: &str) -> Result<()> {
        let replaced = self.picker_ask(false)?;
        self.tool("new_document", None)?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":"Replacement content must never be saved by an old picker"})),
            )?;
        let expected = self.picker_capture()?;
        let target = self.out("refused-replacement.docx");
        let ui = self.picker_choose(&replaced, &target, false)?;
        let after = self.picker_capture()?;
        self.set_fact(
            "chooserReplacement",
            json!({"before":expected,"after":after,"outputExists":target.exists(),"ui":ui}),
        );
        ensure(
            !target.exists()
                && ui["status"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("document changed"),
            "Late SaveAs failed to refuse replacement",
        )?;
        self.picker_same(&expected, &original_hash)?;
        self.checks.push(
            "Late physical SaveAs refuses replacement before output and preserves unsaved content"
                .into(),
        );
        Ok(())
    }
    fn change_revision(&mut self, original_hash: &str) -> Result<()> {
        self.picker_reopen()?;
        let edited = self.picker_ask(false)?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "ui.backstage",
                Some(json!({"value":true,"page":"export"})),
            )?;
        ensure(
            self.app_ui()?["ui"]["backstage"] == true,
            "Backstage did not open while chooser pending",
        )?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":"Revision while native chooser is open"})),
            )?;
        let expected = self.picker_capture()?;
        let target = self.out("refused-revision.docx");
        let ui = self.picker_choose(&edited, &target, false)?;
        ensure(
            !target.exists()
                && ui["status"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("document changed")
                && ui["ui"]["backstage"] == false,
            "Late SaveAs failed to reveal refusal outside Backstage",
        )?;
        self.picker_same(&expected, &original_hash)?;
        self.screenshot("chooser-owner-refusal-visible.png")?;
        self.checks
            .push("Late physical SaveAs refuses newer edits and preserves dirty document".into());
        Ok(())
    }
    fn cancel_stale(&mut self, original_hash: &str) -> Result<()> {
        self.picker_reopen()?;
        let canceled = self.picker_ask(false)?;
        self.tool("new_document", None)?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":"Cancellation preserves this newer document"})),
            )?;
        let expected = self.picker_capture()?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&canceled["id"])?;
        self.picker_same(&expected, &original_hash)?;
        self.checks
            .push("Canceling a stale native chooser preserves replacement content and path".into());
        Ok(())
    }
    fn stale_open(&mut self, original_hash: &str) -> Result<()> {
        self.picker_reopen()?;
        let opened = self.picker_ask(true)?;
        self.tool("new_document", None)?;
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "text.insert",
                Some(json!({"text":"Open must not prompt to replace this bystander"})),
            )?;
        let expected = self.picker_capture()?;
        let source = self.source.clone();
        let ui = self.picker_choose(&opened, &source, true)?;
        ensure(
            ui["dialog"].is_null()
                && ui["status"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("document changed"),
            "Late Open touched bystander",
        )?;
        self.picker_same(&expected, &original_hash)?;
        self.checks.push(
            "Late physical Open refuses stale owner without a bystander Save Changes prompt".into(),
        );
        Ok(())
    }
}
