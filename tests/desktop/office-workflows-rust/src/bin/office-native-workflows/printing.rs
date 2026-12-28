use super::*;
impl Native {
    pub(super) fn print_pdf_files(&self) -> Result<Vec<PathBuf>> {
        Ok(fs::read_dir("/tmp")?
            .filter_map(|row| row.ok().map(|r| r.path()))
            .filter(|path| {
                path.file_name().is_some_and(|name| {
                    name.to_string_lossy().starts_with("wordcraft-print-")
                        && name.to_string_lossy().ends_with(".pdf")
                })
            })
            .collect())
    }
    pub(super) fn viewer_choosers(&self, viewer_pid: i64, viewer_id: &Value) -> Result<Vec<Value>> {
        let backend = self.facts["privateChooser"]["backendPid"]
            .as_i64()
            .ok_or("Private chooser PID missing")?;
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .filter(|row| {
                row["id"] != *viewer_id
                    && (row["pid"] == viewer_pid || row["pid"] == backend)
                    && ["con", "floating_con"].contains(&row["type"].as_str().unwrap_or(""))
            })
            .cloned()
            .collect())
    }
    pub(super) fn document_probe(&mut self) -> Result<()> {
        ensure(
            self.options.app == "writer" && self.chooser.is_some(),
            "Writer private Print probe required",
        )?;
        let original = sha(&self.source)?;
        self.show_print(&original)?;
        if self.options.pdf_viewer.is_some() {
            self.viewer_print(&original)?;
        } else {
            self.missing_viewer(&original)?;
        }
        self.key(&["-k", "Escape"])?;
        wait("Escape dismisses provider Print page", || {
            Ok((self.app_ui()?["ui"]["backstage"] == false).then_some(()))
        })?;
        let after_ui = self.app_ui()?;
        self.set_fact("printAfterEscape", after_ui);
        ensure(
            sha(&self.source)? == original,
            "Print handoff changed source",
        )?;
        self.checks
            .push("Physical Print invocation and Escape preserve the captured saved source".into());
        self.export_print_copy(&original)
    }
    fn export_print_copy(&mut self, original: &str) -> Result<()> {
        let pdf_tools = self
            .options
            .pdf_tools
            .as_ref()
            .ok_or("PDF tools required")?
            .clone();
        let info = pdf_tools.join("bin/pdfinfo");
        let text = pdf_tools.join("bin/pdftotext");
        executable(&info)?;
        executable(&text)?;
        self.cancel_pdf(&original)?;
        self.invalid_pdf(&original)?;
        let target = self.print_copy(&original)?;
        self.check_copy(&target, &text, &info)?;
        self.key(&["-k", "Escape"])?;
        Ok(())
    }
    pub(super) fn show_print(&mut self, original: &str) -> Result<()> {
        let before_ui = self.app_ui()?;
        self.set_fact("printBefore", before_ui);
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        let print = wait("physical Print opens provider Print page", || {
            let ui = self.app_ui()?;
            Ok(
                (ui["ui"]["backstage"] == true && ui["ui"]["backstagePage"] == "print")
                    .then_some(ui),
            )
        })?;
        self.set_fact("printAfter", print);
        self.screenshot("print-page.png")?;
        ensure(
            sha(&self.source)? == original,
            "Print page mutated saved source",
        )?;
        self.pointer_start()?;
        Ok(())
    }
    pub(super) fn missing_viewer(&mut self, original: &str) -> Result<()> {
        self.pointer_events(400.0, 169.0, &["p", "r"])?;
        wait("unavailable PDF viewer exposes document status", || {
            Ok((self.app_ui()?["ui"]["backstage"] == false).then_some(()))
        })?;
        let log = fs::read_to_string(self.out("wordcraft.log"))?;
        ensure(
            log.to_lowercase().contains("print failed:")
                && self.print_pdf_files()?.is_empty()
                && sha(&self.source)? == original,
            "Failed PDF viewer handoff did not expose failure and clean temporary PDF",
        )?;
        self.checks.push(
            "Unavailable viewer failure exposes document status and removes temporary PDF".into(),
        );
        Ok(())
    }
}
