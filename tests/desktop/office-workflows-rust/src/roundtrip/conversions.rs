use super::*;

impl Workflow {
    pub(super) fn writer_conversion(&mut self, sources: &Paths, baseline: &Facts) -> Result<()> {
        let original = &sources["writer"];
        let source_hash = formats::digest(original)?;
        let odt = self.out("writer.odt");
        let back = self.out("writer-odt-back.docx");
        self.call(
            "writer-odt",
            vec![
                self.options.writer.display().to_string(),
                "convert".into(),
                original.display().to_string(),
                odt.display().to_string(),
            ],
            true,
        )?;
        ensure(
            formats::package_kind(&odt) == "odt",
            "Writer ODT container mismatch",
        )?;
        self.call(
            "writer-odt-back",
            vec![
                self.options.writer.display().to_string(),
                "convert".into(),
                odt.display().to_string(),
                back.display().to_string(),
            ],
            true,
        )?;
        Self::assert_source(original, &source_hash)?;
        let diff = formats::differences(&baseline["writer"], &formats::writer(&back)?);
        save(&self.out("writer-odt-differences.json"), &json!(diff))?;
        self.capability(
            "APP-OFFICE-01",
            "DOCX to ODT and back",
            if diff.is_empty() {
                "fixture_verified"
            } else {
                "degraded"
            },
            json!({"differences":diff}),
        );
        self.odt_copy(&odt, &back)?;
        Ok(())
    }
    pub(super) fn odt_copy(&mut self, odt: &Path, back: &Path) -> Result<()> {
        let odt_before = formats::digest(&odt)?;
        let odt_copy = self.out("writer-copy.odt");
        let odt_copy_docx = self.out("writer-odt-copy.docx");
        let mut args = vec![
            self.options.writer.display().to_string(),
            "run".into(),
            "--file".into(),
            odt.display().to_string(),
        ];
        args.extend(Self::action_list(&[
            ("caret.docEnd".into(), json!({})),
            (
                "text.insert".into(),
                json!({"text":" Temporary reversible edit."}),
            ),
            ("edit.undo".into(), json!({})),
        ])?);
        args.extend(["--save".into(), odt_copy.display().to_string()]);
        self.call("writer-odt-edit-undo", args, true)?;
        Self::assert_source(&odt, &odt_before)?;
        ensure(
            formats::package_kind(&odt_copy) == "odt",
            "Writer ODT copy container mismatch",
        )?;
        self.call(
            "writer-odt-copy-check",
            vec![
                self.options.writer.display().to_string(),
                "convert".into(),
                odt_copy.display().to_string(),
                odt_copy_docx.display().to_string(),
            ],
            true,
        )?;
        let odt_diff =
            formats::differences(&formats::writer(&back)?, &formats::writer(&odt_copy_docx)?);
        self.capability(
            "APP-OFFICE-01",
            "ODT same-format edit/undo/save-copy/reopen",
            if odt_diff.is_empty() {
                "fixture_verified"
            } else {
                "degraded"
            },
            json!({"differences":odt_diff,
           "scope":"Starts with the separately measured degraded DOCX-to-ODT fixture; \
                    does not erase those conversion losses"}),
        );
        Ok(())
    }
    pub(super) fn sheet_conversion(&mut self, sources: &Paths) -> Result<()> {
        let sheet_source = &sources["sheet"];
        let source_hash = formats::digest(sheet_source)?;
        let result = self.call(
            "sheet-ods",
            vec![
                self.options.sheet.display().to_string(),
                "convert".into(),
                sheet_source.display().to_string(),
                self.out("sheet.ods").display().to_string(),
            ],
            false,
        )?;
        Self::assert_source(sheet_source, &source_hash)?;
        self.capability(
            "APP-OFFICE-02",
            "ODS export",
            if result.returncode != 0 {
                "unsupported"
            } else {
                "format_probe_required"
            },
            json!({"providerReturncode":result.returncode,"reason":result.stderr.trim()}),
        );
        Ok(())
    }
    pub(super) fn slides_conversion(&mut self, sources: &Paths) -> Result<()> {
        let slides_source = &sources["slides"];
        let source_hash = formats::digest(slides_source)?;
        let odp = self.out("slides.odp");
        let result = self.call(
            "slides-odp",
            vec![
                self.options.slides.display().to_string(),
                "convert".into(),
                slides_source.display().to_string(),
                odp.display().to_string(),
            ],
            false,
        )?;
        Self::assert_source(slides_source, &source_hash)?;
        let actual = if odp.exists() {
            formats::package_kind(&odp)
        } else {
            "absent"
        };
        self.capability("APP-OFFICE-03","ODP export",if result.returncode==0&&actual!="odp"{
                "provider_defect"}else if result.returncode!=0{"unsupported"}else{"fixture_verified"},
            json!({"providerReturncode":result.returncode,"expectedFormat":"odp","actualFormat":actual,
                    "outputSha256":if odp.exists(){Some(formats::digest(&odp)?)}else{None}}));
        Ok(())
    }
}
