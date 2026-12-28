use super::*;
impl Native {
    fn open_viewer_save(&mut self, pid: i64, viewer: &Value) -> Result<Value> {
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        thread::sleep(Duration::from_millis(500));
        self.pointer_events(1150.0, 726.0, &["p", "r"])?;
        wait("exact viewer Print Save chooser maps", || {
            Ok(self
                .viewer_choosers(pid, &viewer["id"])?
                .into_iter()
                .find(|row| row["focused"] == true))
        })
    }
    pub(super) fn viewer_absent(&mut self, pid: i64, viewer: &Value, id: &Value) -> Result<()> {
        wait("captured viewer Save chooser retires", || {
            Ok((!self
                .viewer_choosers(pid, &viewer["id"])?
                .iter()
                .any(|row| row["id"] == *id))
            .then_some(()))
        })
    }
    pub(super) fn cancel_viewer_save(
        &mut self,
        pid: i64,
        viewer: &Value,
        original: &str,
        pdf: &Path,
    ) -> Result<()> {
        let first = self.open_viewer_save(pid, viewer)?;
        self.key(&["-k", "Escape"])?;
        self.viewer_absent(pid, viewer, &first["id"])?;
        ensure(
            sha(&self.source)? == original && formats::package_kind(&pdf) == "pdf",
            "Viewer Print Save cancellation changed source or temporary PDF",
        )?;
        self.checks
            .push("Viewer Print Save chooser cancellation preserves source and print PDF".into());
        Ok(())
    }
    pub(super) fn invalid_viewer_save(
        &mut self,
        pid: i64,
        viewer: &Value,
        original: &str,
    ) -> Result<()> {
        let second = self.open_viewer_save(pid, viewer)?;
        let known = self
            .viewer_choosers(pid, &viewer["id"])?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", "/source/nonexistent-viewer-print-folder/failed.pdf"])?;
        self.key(&["-k", "Return"])?;
        let error = wait("viewer Print Save unavailable destination error", || {
            Ok(self
                .viewer_choosers(pid, &viewer["id"])?
                .into_iter()
                .find(|row| !known.contains(&row["id"])))
        })?;
        self.screenshot("viewer-print-unavailable.png")?;
        self.key(&["-k", "Escape"])?;
        self.viewer_absent(pid, viewer, &error["id"])?;
        self.key(&["-k", "Escape"])?;
        self.viewer_absent(pid, viewer, &second["id"])?;
        ensure(
            sha(&self.source)? == original,
            "Viewer Print Save unavailable destination changed source",
        )?;
        self.checks.push(
            "Viewer Print Save unavailable destination exposes owned error and cancels".into(),
        );
        Ok(())
    }
    pub(super) fn viewer_copy(
        &mut self,
        pid: i64,
        viewer: &Value,
        original: &str,
    ) -> Result<PathBuf> {
        let third = self.open_viewer_save(pid, viewer)?;
        let printed = self.out("viewer-printed.pdf");
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", printed.to_str().ok_or("Printed PDF path")?])?;
        self.key(&["-k", "Return"])?;
        self.viewer_absent(pid, viewer, &third["id"])?;
        wait("viewer Print Save PDF publication", || {
            Ok(printed.is_file().then_some(()))
        })?;
        ensure(
            formats::package_kind(&printed) == "pdf" && sha(&self.source)? == original,
            "Viewer Print Save failed or changed source",
        )?;
        Ok(printed)
    }
    pub(super) fn check_viewer_copy(&mut self, printed: &Path) -> Result<()> {
        let pdf_tools = self
            .options
            .pdf_tools
            .as_ref()
            .ok_or("PDF tools required")?;
        let text = self.command(
            pdf_tools
                .join("bin/pdftotext")
                .to_str()
                .ok_or("PDF text tool")?,
            &[printed.to_str().ok_or("Printed PDF")?, "-"],
        )?;
        ensure(
            text.contains("Workflow heading") && text.contains("Second section."),
            "Viewer Print Save omitted document content",
        )?;
        self.set_fact(
            "nativePrintedPdf",
            json!({"path":printed,"sha256":sha(&printed)?,"text":text}),
        );
        self.checks.push(
            "Viewer Print Save produces independently parsed PDF content without source mutation"
                .into(),
        );
        Ok(())
    }
}
