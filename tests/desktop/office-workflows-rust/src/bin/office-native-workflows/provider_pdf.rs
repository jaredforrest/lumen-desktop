use super::*;
impl Native {
    pub(super) fn provider_pdf_open(&mut self) -> Result<Value> {
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        if self.options.app == "slides" {
            let ui = wait("presentation Print to PDF dialog", || {
                let ui = self.app_ui()?;
                Ok((!ui["dialog"].is_null()).then_some(ui))
            })?;
            self.set_fact("providerPrintOptions", ui);
            self.screenshot("provider-print-options.png")?;
            // The isolated compositor fixes the presentation window at 1440x1000.
            // The painted dialog's Save PDF button is centered at this point.
            self.pointer_events(854.0, 528.0, &["p", "r"])?;
        }
        self.chooser()
    }
    pub(super) fn pdf_output(&mut self) -> Result<()> {
        ensure(
            self.chooser.is_some() && ["sheet", "slides"].contains(&self.options.app.as_str()),
            "Private provider PDF chooser required",
        )?;
        self.pointer_start()?;
        let original = sha(&self.source)?;
        self.cancel_provider_pdf(&original)?;
        self.invalid_provider_pdf(&original)?;
        let target = self.publish_provider_pdf(&original)?;
        self.inspect_provider_pdf(&target)?;
        if self.options.app == "slides" {
            self.held_revision(&original)?;
            self.held_replacement(&original)?;
            self.no_pages(&original)?;
        }
        Ok(())
    }
    pub(super) fn cancel_provider_pdf(&mut self, original: &str) -> Result<()> {
        let first = self.provider_pdf_open()?;
        self.screenshot("provider-pdf-cancel.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&first["id"])?;
        ensure(
            self.owned_choosers()?.is_empty()
                && sha(&self.source)? == original
                && !self.out("provider-print-copy.pdf").exists(),
            "PDF chooser Cancel mutated source or output",
        )?;
        self.checks.push(
            "Provider Print to PDF native chooser cancels without output or source mutation".into(),
        );
        Ok(())
    }
    pub(super) fn invalid_provider_pdf(&mut self, original: &str) -> Result<()> {
        let second = self.provider_pdf_open()?;
        let known = self
            .owned_choosers()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[
            "--",
            "/source/nonexistent-provider-output-folder/failed.pdf",
        ])?;
        self.key(&["-k", "Return"])?;
        let error = wait("provider PDF destination error", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|row| !known.contains(&row["id"])))
        })?;
        self.screenshot("provider-pdf-error.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&error["id"])?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&second["id"])?;
        ensure(
            sha(&self.source)? == original,
            "Unavailable PDF destination mutated source",
        )?;
        self.checks
            .push("Unavailable provider PDF destination remains an owned chooser error".into());
        Ok(())
    }
    pub(super) fn publish_provider_pdf(&mut self, original: &str) -> Result<PathBuf> {
        let third = self.provider_pdf_open()?;
        let target = self.out("provider-print-copy.pdf");
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", target.to_str().ok_or("PDF target")?])?;
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&third["id"])?;
        wait("provider PDF publication", || {
            Ok(target.is_file().then_some(()))
        })?;
        ensure(
            formats::package_kind(&target) == "pdf" && sha(&self.source)? == original,
            "Provider PDF output missing or source changed",
        )?;
        Ok(target)
    }
    pub(super) fn inspect_provider_pdf(&mut self, target: &Path) -> Result<()> {
        let tools = self
            .options
            .pdf_tools
            .as_ref()
            .ok_or("PDF tools required")?;
        let text = tools.join("bin/pdftotext");
        let info = tools.join("bin/pdfinfo");
        executable(&text)?;
        executable(&info)?;
        let contents = self.command(
            text.to_str().ok_or("PDF text tool")?,
            &[target.to_str().ok_or("PDF target")?, "-"],
        )?;
        let metadata = self.command(
            info.to_str().ok_or("PDF info tool")?,
            &[target.to_str().ok_or("PDF target")?],
        )?;
        let expected = if self.options.app == "sheet" {
            ["60", "#NAME?"]
        } else {
            ["Synthetic title", "Second slide"]
        };
        ensure(
            expected.iter().all(|marker| contents.contains(marker)) && metadata.contains("Pages:"),
            "Independent provider PDF content missing",
        )?;
        self.set_fact(
            "providerPrintedPdf",
            json!({"path":target,"sha256":sha(&target)?,"text":contents,"metadata":metadata}),
        );
        self.checks.push("Provider Print to PDF Save publishes independently parsed content without source mutation"
                .into());
        Ok(())
    }
}
