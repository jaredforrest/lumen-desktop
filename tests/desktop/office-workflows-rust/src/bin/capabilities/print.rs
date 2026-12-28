use super::*;

impl Runner {
    pub(super) fn print_sheet(&mut self, out: &Path) -> Result<()> {
        let sheet = out.join("print-source.xlsx");
        let pdf = out.join("printed.pdf");
        let got = self.call(
            "sheet-create",
            &self.o.sheet.clone(),
            &[
                vec!["run".to_owned()],
                actions(&[
                    (
                        "cell.set",
                        json!({"cell":"A1","input":"Document print fixture"}),
                    ),
                    ("cell.set", json!({"cell":"B2","input":"42"})),
                ]),
                vec![
                    "--out".to_owned(),
                    sheet.display().to_string(),
                    "--quiet".to_owned(),
                ],
            ]
            .concat(),
        )?;
        self.check("Spreadsheet print source created", got.status.success())?;
        let sheet_hash = formats::digest(&sheet)?;
        let got = self.call(
            "sheet-print-file",
            &self.o.sheet.clone(),
            &[
                vec![
                    "run".to_owned(),
                    "--in".to_owned(),
                    sheet.display().to_string(),
                ],
                actions(&[("file.print", json!({"path":pdf}))]),
                vec!["--quiet".to_owned()],
            ]
            .concat(),
        )?;
        self.check(
            "Spreadsheet print produces PDF without source mutation",
            got.status.success()
                && formats::package_kind(&pdf) == "pdf"
                && formats::digest(&sheet)? == sheet_hash,
        )?;
        self.check_pdf(&pdf)?;
        self.refuse_missing_parent(out, &sheet, &sheet_hash)
    }
    fn refuse_missing_parent(&mut self, out: &Path, sheet: &Path, sheet_hash: &str) -> Result<()> {
        let unavailable = out.join("missing-parent/failed.pdf");
        let got = self.call(
            "sheet-print-unavailable-file",
            &self.o.sheet.clone(),
            &[
                vec![
                    "run".to_owned(),
                    "--in".to_owned(),
                    sheet.display().to_string(),
                ],
                actions(&[("file.print", json!({"path":unavailable}))]),
                vec!["--quiet".to_owned()],
            ]
            .concat(),
        )?;
        self.check(
            "Unavailable PDF destination preserves source",
            !got.status.success()
                && !unavailable.exists()
                && formats::digest(&sheet)? == sheet_hash,
        )?;
        Ok(())
    }
    fn check_pdf(&mut self, pdf: &Path) -> Result<()> {
        let info = self.call(
            "sheet-print-info",
            &self.o.pdf_tools.join("bin/pdfinfo"),
            &[pdf.display().to_string()],
        )?;
        let text = self.call(
            "sheet-print-text",
            &self.o.pdf_tools.join("bin/pdftotext"),
            &[pdf.display().to_string(), "-".to_owned()],
        )?;
        self.check(
            "Independent PDF tools parse pages and contents",
            info.status.success()
                && text.status.success()
                && String::from_utf8_lossy(&info.stdout).contains("Pages:")
                && String::from_utf8_lossy(&text.stdout).contains("Document print fixture")
                && String::from_utf8_lossy(&text.stdout).contains("42"),
        )?;
        Ok(())
    }
}
