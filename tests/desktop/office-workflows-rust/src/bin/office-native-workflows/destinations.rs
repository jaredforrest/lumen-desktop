use super::*;
impl Native {
    pub(super) fn legitimate_copy(&mut self, original_hash: &str) -> Result<()> {
        self.picker_reopen()?;
        let legitimate = self.picker_ask(false)?;
        let target = self.out("legitimate-copy.docx");
        self.picker_choose(&legitimate, &target, false)?;
        wait("same-owner SaveAs writes a copy", || {
            Ok(target.is_file().then_some(()))
        })?;
        ensure(
            formats::writer(&target)? == formats::writer(&self.source)?
                && sha(&self.source)? == original_hash,
            "Legitimate SaveAs changed content or original",
        )?;
        let info = self.control_command("file.info")?;
        ensure(
            info["path"] == target.display().to_string() && info["dirty"] == false,
            "Legitimate SaveAs did not adopt copy cleanly",
        )?;
        self.set_fact(
            "chooserLegitimateCopy",
            json!({"path":target,"sha256":sha(&target)?,"document":formats::writer(&target)?}),
        );
        self.checks.push(
            "Legitimate same-owner SaveAs persists independently parsed complete content".into(),
        );
        Ok(())
    }
    pub(super) fn unavailable_folder(&mut self, original_hash: &str) -> Result<()> {
        let failed = self.picker_ask(false)?;
        let expected = self.picker_capture()?;
        let known = self
            .owned_choosers()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[
            "--",
            "/source/nonexistent-chooser-output-folder/refused.docx",
        ])?;
        self.key(&["-k", "Return"])?;
        let error = wait(
            "native chooser presents unavailable destination error",
            || {
                Ok(self
                    .owned_choosers()?
                    .into_iter()
                    .find(|row| !known.contains(&row["id"])))
            },
        )?;
        self.screenshot("chooser-owner-destination-error.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&error["id"])?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&failed["id"])?;
        self.picker_same(&expected, &original_hash)?;
        self.checks.push("Unavailable native SaveAs destination remains a chooser error and Cancel preserves content"
                .into());
        Ok(())
    }
    pub(super) fn ordinary_cancel(&mut self, original_hash: &str) -> Result<()> {
        let canceled = self.picker_ask(false)?;
        let expected = self.picker_capture()?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&canceled["id"])?;
        self.picker_same(&expected, &original_hash)?;
        self.checks
            .push("Ordinary SaveAs Cancel preserves the current content and path".into());
        self.screenshot("chooser-owner-final.png")?;
        Ok(())
    }
}
