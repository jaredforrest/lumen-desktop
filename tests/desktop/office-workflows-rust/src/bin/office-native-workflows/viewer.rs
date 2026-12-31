use super::*;
impl Native {
    pub(super) fn viewer_print(&mut self, original: &str) -> Result<()> {
        let (viewer, pdf) = self.wait_for_viewer()?;
        let pid = self.check_viewer(&viewer, &pdf)?;
        self.preview_print()?;
        self.cancel_viewer_save(pid, &viewer, original, &pdf)?;
        self.invalid_viewer_save(pid, &viewer, original)?;
        let printed = self.viewer_copy(pid, &viewer, original)?;
        self.check_viewer_copy(&printed)?;
        self.command("swaymsg", &[&format!("[con_id={}]", viewer["id"]), "kill"])?;
        wait("captured PDF viewer closes", || {
            let tree = self.tree()?;
            let mut all = Vec::new();
            nodes(&tree, &mut all);
            Ok((!all.into_iter().any(|row| row["id"] == viewer["id"])).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn wait_for_viewer(&mut self) -> Result<(Value, PathBuf)> {
        self.pointer_events(400.0, 169.0, &["p", "r"])?;
        let viewer = wait("configured PDF browser maps", || {
            let tree = self.tree()?;
            let mut all = Vec::new();
            nodes(&tree, &mut all);
            Ok(all
                .into_iter()
                .find(|row| {
                    ["brave-browser", "brave"].contains(&row["app_id"].as_str().unwrap_or(""))
                        && row["pid"].as_i64().is_some()
                })
                .cloned())
        })?;
        let pdf = wait("print handoff retains a single temporary PDF", || {
            let files = self.print_pdf_files()?;
            Ok((files.len() == 1).then(|| files[0].clone()))
        })?;
        ensure(
            formats::package_kind(&pdf) == "pdf",
            "Print handoff did not produce a PDF",
        )?;
        Ok((viewer, pdf))
    }
    pub(super) fn check_viewer(&mut self, viewer: &Value, pdf: &Path) -> Result<i64> {
        let pid = viewer["pid"].as_i64().ok_or("Viewer PID missing")?;
        let cmdline = fs::read(format!("/proc/{pid}/cmdline"))?;
        save(
            &self.out("viewer-cmdline.json"),
            &json!({"pid":pid,"args":cmdline.split(|byte|*byte==0).filter(|part|!part.is_empty()).map(
                        |part|String::from_utf8_lossy(part).to_string()).collect::<Vec<_>>(),"pdf":pdf}),
        )?;
        let pdf_argument = pdf.to_string_lossy();
        ensure(
            cmdline.split(|byte| *byte == 0).any(|part| {
                part == pdf_argument.as_bytes()
                    || part
                        .strip_suffix(pdf_argument.as_bytes())
                        .is_some_and(|prefix| prefix.last() == Some(&b' '))
            }),
            "Browser process does not own the exact print PDF",
        )?;
        self.screenshot("print-viewer.png")?;
        let (width, height, nonblack) = rasters::nonblack_pixels(&self.out("print-viewer.png"))?;
        ensure(nonblack > width * height / 4, "PDF viewer paint is blank")?;
        self.set_fact("actualPdfViewer",json!({"native":viewer,"executable":fs::read_link(format!("/proc/{pid}/exe"))?,
                    "path":pdf,"sha256":sha(&pdf)?,"paintedNonBlackPixels":nonblack}));
        self.checks.push(
            "Configured retained browser maps with the exact temporary print PDF after delayed Rust handoff".into());
        Ok(pid)
    }
    pub(super) fn preview_print(&mut self) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "p", "-m", "ctrl"])?;
        thread::sleep(Duration::from_millis(700));
        self.screenshot("viewer-print-preview.png")?;
        ensure(
            !rasters::compare_rasters(
                &[self.out("print-viewer.png")],
                &[self.out("viewer-print-preview.png")],
            )?
            .is_empty(),
            "Browser Print preview did not visibly open",
        )?;
        self.key(&["-k", "Escape"])?;
        thread::sleep(Duration::from_millis(350));
        self.screenshot("viewer-print-after-escape.png")?;
        self.checks.push(
            "Retained PDF viewer opens a physical Print preview and Escape cancels it".into(),
        );
        Ok(())
    }
}
