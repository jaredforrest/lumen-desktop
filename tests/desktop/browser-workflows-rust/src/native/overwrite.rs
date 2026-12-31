use super::*;

impl Native {
    pub(super) fn overwrite_confirmation(
        &mut self,
        chooser: &Value,
        existing: &HashSet<Value>,
        name: &str,
    ) -> Result<Value> {
        let question = wait(
            "real focused portal existing-target confirmation",
            Duration::from_secs(15),
            || {
                let rows = self
                    .windows()?
                    .into_iter()
                    .filter(|row| !existing.contains(&row["id"]))
                    .collect::<Vec<_>>();
                ensure(rows.len() <= 1, "Ambiguous overwrite confirmation")?;
                Ok(rows
                    .into_iter()
                    .find(|row| row["focused"] == true && row["visible"] == true))
            },
        )?;
        let facts = self.portal_facts.as_ref().ok_or("portal facts")?;
        ensure(
            question["pid"] == facts["backendPid"]
                && question["lumen_relationships"]["parent"] == chooser["id"]
                && question["id"] != chooser["id"],
            "Portal confirmation relationship wrong",
        )?;
        save(
            &self.out.join(format!("overwrite-{name}-tree.json")),
            &self.tree()?,
        )?;
        self.capture(&format!("overwrite-{name}.png"))?;
        Ok(question)
    }
    pub(super) fn overwrite(&mut self) -> Result<()> {
        let target = self.downloads.join("report.html");
        fs::write(&target, "original disposable contents")?;
        let original = hash(&fs::read(&target)?);
        self.cancel_overwrite(&target, &original)?;
        self.confirm_overwrite(&target, &original)?;
        self.verify_replacement(&target, &original)
    }
    pub(super) fn open_overwrite(&mut self, target: &Path, action: &str) -> Result<(Value, Value)> {
        let chooser = self.open_save()?;
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.choose_path(&target, &chooser, true)?;
        let question = self.overwrite_confirmation(&chooser, &existing, action)?;
        Ok((chooser, question))
    }
    pub(super) fn cancel_overwrite(&mut self, target: &Path, original: &str) -> Result<()> {
        let (chooser, question) = self.open_overwrite(target, "cancel")?;
        ensure(
            hash(&fs::read(&target)?) == original,
            "Overwrite changed target before confirmation",
        )?;
        save(
            &self.out.join("overwrite-confirmation-tree.json"),
            &self.tree()?,
        )?;
        self.capture("overwrite-confirmation.png")?;
        self.key(&["-k", "Escape"])?;
        wait(
            "actual portal overwrite Cancel",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != question["id"])
                    .then_some(()))
            },
        )?;
        ensure(
            self.windows()?.iter().any(|row| row["id"] == chooser["id"])
                && hash(&fs::read(&target)?) == original,
            "Overwrite cancel did not preserve chooser and target",
        )?;
        self.dismiss_chooser(&chooser)
    }
    pub(super) fn dismiss_chooser(&mut self, chooser: &Value) -> Result<()> {
        self.key(&["-k", "Escape"])?;
        wait(
            "chooser cancellation after overwrite refusal",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        wait(
            "page focus after overwrite refusal",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks.push(
            "Real portal overwrite Cancel preserves exact existing target hash and returns chooser/page focus".into());
        Ok(())
    }
    pub(super) fn confirm_overwrite(&mut self, target: &Path, original: &str) -> Result<()> {
        let (chooser, question) = self.open_overwrite(target, "replace")?;
        ensure(
            hash(&fs::read(&target)?) == original,
            "Overwrite changed target before Replace",
        )?;
        self.key(&["-M", "alt", "-k", "r", "-m", "alt"])?;
        wait(
            "explicit native portal Replace",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != question["id"] && row["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        wait(
            "captured target replaced after confirmation",
            Duration::from_secs(15),
            || Ok((target.exists() && hash(&fs::read(&target)?) != original).then_some(())),
        )?;
        Ok(())
    }
    pub(super) fn verify_replacement(&mut self, target: &Path, original: &str) -> Result<()> {
        let bytes = fs::read(&target)?;
        ensure(
            bytes
                .windows(b"Disposable local page".len())
                .any(|row| row == b"Disposable local page"),
            "Replaced target content missing",
        )?;
        self.navigate("brave://downloads")?;
        let complete = wait(
            "actual saved-page provider complete after Replace",
            Duration::from_secs(15),
            || {
                Ok(self.ui_downloads()?.into_iter().find(|row| {
                    row["filePath"] == target.display().to_string() && row["state"] == 2
                }))
            },
        )?;
        self.wait_capture(
            &Self::download_control(&complete["id"], "#content")?,
            "overwrite-completed-download.png",
            None,
            None,
        )?;
        save(
            &self.out.join("overwrite-result.json"),
            &json!({"target":target,"beforeSha256":original,"afterSha256":hash(&bytes),"bytes":bytes.len(),
                    "download":complete,"portal":self.portal_facts}),
        )?;
        self.checks.push("Explicit native portal Replace commits exact captured target and completed provider record \
            after confirmation".into());
        self.finish_result()
    }
}
