use super::*;
impl Native {
    pub(super) fn open_pdf(&mut self) -> Result<Value> {
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        wait("Print page before PDF export", || {
            Ok((self.app_ui()?["ui"]["backstagePage"] == "print").then_some(()))
        })?;
        self.pointer_events(400.0, 272.0, &["p", "r"])?;
        self.chooser()
    }
    pub(super) fn cancel_pdf(&mut self, original: &str) -> Result<()> {
        let mut baseline = Vec::new();
        for row in fs::read_dir(&self.options.output)? {
            let path = row?.path();
            if path.extension().is_some_and(|v| v == "pdf") {
                baseline.push((path.clone(), sha(&path)?));
            }
        }
        let first = self.open_pdf()?;
        self.screenshot("print-pdf-cancel.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&first["id"])?;
        ensure(
            sha(&self.source)? == original
                && baseline
                    .iter()
                    .all(|(path, hash)| sha(path).ok().as_ref() == Some(hash)),
            "PDF chooser Cancel mutated source or existing output",
        )?;
        self.checks
            .push("Physical PDF export chooser cancellation preserves source and output".into());
        Ok(())
    }
    pub(super) fn invalid_pdf(&mut self, original: &str) -> Result<()> {
        let second = self.open_pdf()?;
        let known = self
            .owned_choosers()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", "/source/nonexistent-print-folder/failed.pdf"])?;
        self.key(&["-k", "Return"])?;
        let error = wait("owned PDF chooser reports unavailable destination", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|row| !known.contains(&row["id"])))
        })?;
        self.screenshot("print-pdf-unavailable.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&error["id"])?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&second["id"])?;
        ensure(
            sha(&self.source)? == original,
            "Unavailable PDF destination changed source",
        )?;
        self.checks
            .push("Unavailable PDF destination remains an owned chooser error".into());
        Ok(())
    }
    pub(super) fn print_copy(&mut self, original: &str) -> Result<PathBuf> {
        let third = self.open_pdf()?;
        let target = self.out("print-copy.pdf");
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", target.to_str().ok_or("PDF path")?])?;
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&third["id"])?;
        wait("explicit PDF copy publication", || {
            Ok(target.is_file().then_some(()))
        })?;
        ensure(
            formats::package_kind(&target) == "pdf" && sha(&self.source)? == original,
            "PDF export missing or source changed",
        )?;
        Ok(target)
    }
    pub(super) fn check_copy(&mut self, target: &Path, text: &Path, info: &Path) -> Result<()> {
        let pdf_text = self.command(
            text.to_str().ok_or("PDF text tool")?,
            &[target.to_str().ok_or("PDF path")?, "-"],
        )?;
        let metadata = self.command(
            info.to_str().ok_or("PDF info tool")?,
            &[target.to_str().ok_or("PDF path")?],
        )?;
        ensure(
            pdf_text.contains("Workflow heading")
                && pdf_text.contains("Second section.")
                && metadata.contains("Pages:"),
            "Independent PDF content missing",
        )?;
        self.set_fact(
            "nativePdfCopy",
            json!({"path":target,"sha256":sha(&target)?,"text":pdf_text,"metadata":metadata}),
        );
        self.checks.push(
            "Print-page PDF chooser publishes independently parsed content without source mutation"
                .into(),
        );
        Ok(())
    }
}
