use super::*;

impl Workflow {
    pub(super) fn pdf(
        &mut self,
        app: &str,
        source: &Path,
        label: &str,
        expected_text: &[&str],
    ) -> Result<Value> {
        let before = formats::digest(source)?;
        let target = self.out(&format!("{label}.pdf"));
        let program = self.options.app(app)?.display().to_string();
        if app == "sheet" {
            let mut args = vec![
                program,
                "run".into(),
                "--in".into(),
                source.display().to_string(),
            ];
            args.extend(Self::action_list(&[(
                "file.exportPdf".into(),
                json!({"path":target,"sheets":"all"}),
            )])?);
            args.push("--quiet".into());
            self.call(label, args, true)?;
        } else {
            self.call(
                label,
                vec![
                    program,
                    "convert".into(),
                    source.display().to_string(),
                    target.display().to_string(),
                ],
                true,
            )?;
        }
        Self::assert_source(source, &before)?;
        ensure(
            formats::package_kind(&target) == "pdf",
            "PDF export has invalid container",
        )?;
        let (pages, text) = self.pdf_content(label, &target, expected_text)?;
        let images = self.rasterize(label, &target)?;
        Ok(
            json!({"path":target,"sha256":formats::digest(&target)?,"pages":pages,"text":text,"sourceSha256":before,
                    "images":images}),
        )
    }
    fn pdf_content(
        &mut self,
        label: &str,
        target: &Path,
        expected_text: &[&str],
    ) -> Result<(usize, String)> {
        let metadata = self
            .call(
                &format!("{label}-info"),
                vec![
                    self.options.pdf_tool("pdfinfo").display().to_string(),
                    target.display().to_string(),
                ],
                true,
            )?
            .stdout;
        let pages = metadata
            .lines()
            .find_map(|line| line.strip_prefix("Pages:"))
            .ok_or("PDF page count missing")?
            .trim()
            .parse::<usize>()?;
        ensure(pages > 0, "PDF has no pages")?;
        let text = self
            .call(
                &format!("{label}-text"),
                vec![
                    self.options.pdf_tool("pdftotext").display().to_string(),
                    "-layout".into(),
                    target.display().to_string(),
                    "-".into(),
                ],
                true,
            )?
            .stdout;
        for phrase in expected_text {
            ensure(
                text.contains(phrase),
                format!("{label} PDF missing text: {phrase}"),
            )?;
        }
        Ok((pages, text))
    }
    fn rasterize(&mut self, label: &str, target: &Path) -> Result<Vec<PathBuf>> {
        let prefix = format!("{label}-page");
        self.call(
            &format!("{label}-raster"),
            vec![
                self.options.pdf_tool("pdftoppm").display().to_string(),
                "-scale-to".into(),
                "1000".into(),
                "-png".into(),
                target.display().to_string(),
                self.out(&prefix).display().to_string(),
            ],
            true,
        )?;
        let mut images = fs::read_dir(&self.options.output)?
            .filter_map(|row| row.ok().map(|row| row.path()))
            .filter(|path| {
                path.file_name().is_some_and(|name| {
                    name.to_string_lossy().starts_with(&format!("{prefix}-"))
                        && name.to_string_lossy().ends_with(".png")
                })
            })
            .collect::<Vec<_>>();
        images.sort();
        Ok(images)
    }
}
