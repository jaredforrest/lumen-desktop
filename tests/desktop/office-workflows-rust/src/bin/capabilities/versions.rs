use super::*;

impl Runner {
    pub(super) fn versions(&mut self, out: &Path) -> Result<()> {
        let first = out.join("first.docx");
        let second = out.join("second.docx");
        for (label, path, marker) in [
            ("first", &first, "First document marker"),
            ("second", &second, "Second document marker"),
        ] {
            let got = self.writer_run(
                &format!("create-{label}"),
                None,
                Some(path),
                &[("text.insert", json!({"text":marker}))],
            )?;
            self.check(
                "Create version source",
                got.status.success() && Self::word_text(path)?.contains(marker),
            )?;
        }
        let hashes = [formats::digest(&first)?, formats::digest(&second)?];
        self.transitions(out, &first, &second)?;
        self.restore(out, &first)?;
        self.failed_open(out, &first, &second, &hashes)
    }
    fn failed_open(
        &mut self,
        out: &Path,
        first: &Path,
        second: &Path,
        hashes: &[String; 2],
    ) -> Result<()> {
        let failed = out.join("failed-open-output.docx");
        let got = self.writer_run(
            "failed-open",
            Some(&first),
            Some(&failed),
            &[
                ("file.versions", json!({"save":"First only"})),
                ("file.open", json!({"path":out.join("missing.docx")})),
            ],
        )?;
        self.check(
            "Failed open leaves saved documents intact",
            !got.status.success()
                && !failed.exists()
                && formats::digest(&first)? == hashes[0]
                && formats::digest(&second)? == hashes[1],
        )?;
        Ok(())
    }
    fn transitions(&mut self, out: &Path, first: &Path, second: &Path) -> Result<()> {
        for (name, transition, marker) in [
            (
                "new",
                vec![
                    ("file.new", json!({})),
                    ("text.insert", json!({"text":"New document marker"})),
                ],
                "New document marker",
            ),
            (
                "open",
                vec![("file.open", json!({"path":second}))],
                "Second document marker",
            ),
        ] {
            let copy = out.join(format!("{name}-copy.docx"));
            let mut items = vec![("file.versions", json!({"save":"First only"}))];
            items.extend(transition.clone());
            items.extend([("file.versions", json!({})), ("file.recover", json!({}))]);
            let got =
                self.writer_run(&format!("{name}-list"), Some(&first), Some(&copy), &items)?;
            let versions = Self::list(&got, "file.versions")?;
            let recover = Self::list(&got, "file.recover")?;
            self.check(
                &format!("{name} clears previous document snapshots"),
                got.status.success()
                    && versions.last() == Some(&json!([]))
                    && recover == vec![json!([])]
                    && Self::word_text(&copy)?.contains(marker)
                    && !Self::word_text(&copy)?.contains("First document marker"),
            )?;
            let refused = out.join(format!("{name}-misleading-restore.docx"));
            let mut items = vec![("file.versions", json!({"save":"First only"}))];
            items.extend(transition);
            items.push(("file.versions", json!({"restore":0})));
            let got = self.writer_run(
                &format!("{name}-restore"),
                Some(&first),
                Some(&refused),
                &items,
            )?;
            self.check(
                &format!("{name} refuses predecessor snapshot"),
                !got.status.success() && !refused.exists(),
            )?;
        }
        Ok(())
    }
    fn restore(&mut self, out: &Path, first: &Path) -> Result<()> {
        let restored = out.join("same-document-restored.docx");
        let got = self.writer_run(
            "same-document",
            Some(&first),
            Some(&restored),
            &[
                ("file.versions", json!({"save":"First"})),
                ("caret.docEnd", json!({})),
                ("text.insert", json!({"text":" Edited marker"})),
                ("file.versions", json!({"restore":0})),
                ("file.versions", json!({"save":"Second"})),
                ("caret.docEnd", json!({})),
                ("text.insert", json!({"text":" Edited marker"})),
                ("file.versions", json!({"restore":0})),
                ("file.versions", json!({})),
                ("file.versions", json!({"restore":0})),
                ("file.versions", json!({})),
                ("file.recover", json!({})),
            ],
        )?;
        let versions = Self::list(&got, "file.versions")?;
        let recovery = Self::list(&got, "file.recover")?;
        let labels = |value: &Value| {
            value
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| row["label"].as_str().map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        self.check(
            "Repeated same-document restores retain both snapshots",
            got.status.success()
                && Self::word_text(&restored)?.contains("First document marker")
                && !Self::word_text(&restored)?.contains("Edited marker")
                && versions
                    .iter()
                    .rev()
                    .take(2)
                    .all(|v| labels(v) == ["First", "Second"])
                && recovery
                    .last()
                    .is_some_and(|v| labels(v) == ["First", "Second"]),
        )?;
        Ok(())
    }
}
