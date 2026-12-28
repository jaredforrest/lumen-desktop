use super::*;

impl Runner {
    pub(super) fn copies(&mut self, out: &Path) -> Result<()> {
        let source = out.join("version-source.docx");
        let copy = out.join("restored-copy.docx");
        let got = self.writer_run(
            "writer-create",
            None,
            Some(&source),
            &[("text.insert", json!({"text":"Original version marker."}))],
        )?;
        self.check("Version source created", got.status.success())?;
        let source_hash = formats::digest(&source)?;
        let got = self.writer_run(
            "writer-version-restore",
            Some(&source),
            Some(&copy),
            &[
                ("file.versions", json!({"save":"Captured version"})),
                ("caret.docEnd", json!({})),
                ("text.insert", json!({"text":" Later unsaved marker."})),
                ("file.versions", json!({"restore":0})),
                ("file.versions", json!({})),
            ],
        )?;
        self.check(
            "Session restore writes a separate original-content copy",
            got.status.success()
                && String::from_utf8_lossy(&got.stdout).contains("Captured version")
                && Self::word_text(&copy)?.contains("Original version marker.")
                && !Self::word_text(&copy)?.contains("Later unsaved marker.")
                && formats::digest(&source)? == source_hash,
        )?;
        self.verify_copy(out, &source, &copy, &source_hash)
    }
    fn verify_copy(
        &mut self,
        out: &Path,
        source: &Path,
        copy: &Path,
        source_hash: &str,
    ) -> Result<()> {
        let got = self.writer_run(
            "writer-version-reopen",
            Some(&copy),
            None,
            &[("file.versions", json!({}))],
        )?;
        self.check(
            "Saved copy has no persistent version history",
            got.status.success() && Self::list(&got, "file.versions")?.last() == Some(&json!([])),
        )?;
        let invalid = out.join("invalid.docx");
        let got = self.writer_run(
            "writer-invalid-version",
            Some(&source),
            Some(&invalid),
            &[("file.versions", json!({"restore":99}))],
        )?;
        self.check(
            "Unavailable snapshot cannot publish output",
            !got.status.success() && !invalid.exists() && formats::digest(&source)? == source_hash,
        )?;
        Ok(())
    }
}
