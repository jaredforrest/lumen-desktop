use super::*;

impl Native {
    pub(super) fn ui_downloads(&mut self) -> Result<Vec<Value>> {
        Ok(self
            .evaluate(
                "document.querySelector('downloads-manager')?.items_?.map(row=>({\
            id:row.id,filePath:row.filePath,fileName:row.fileName,state:row.state,\
            percent:row.percent,total:String(row.total)}))",
            )?
            .as_array()
            .cloned()
            .unwrap_or_default())
    }
    pub(super) fn new_save(&mut self) -> Result<()> {
        let target = self.downloads.join("new-saved-page.html");
        ensure(!target.exists(), "Save target already exists")?;
        let chooser = self.open_save()?;
        self.choose_path(&target, &chooser, false)?;
        wait(
            "new-file Save provider completion",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|node| node["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        self.save_evidence(&target)?;
        self.verify_saved_page(&target)
    }
    pub(super) fn save_evidence(&mut self, target: &Path) -> Result<()> {
        let files = fs::read_dir(&self.downloads)?
            .filter_map(|row| row.ok())
            .map(|row| row.path())
            .collect::<Vec<_>>();
        save(
            &self.out.join("new-save-observed.json"),
            &json!({"rows":crate::profile::download_rows(&self.profile)?,"files":files}),
        )?;
        if target.exists() {
            fs::copy(&target, self.out.join("new-saved-page.html"))?;
        }
        Ok(())
    }
    pub(super) fn verify_saved_page(&mut self, target: &Path) -> Result<()> {
        self.navigate("brave://downloads")?;
        wait(
            "actual downloads provider UI",
            Duration::from_secs(15),
            || {
                Ok(
                    (self.evaluate("!!document.querySelector('downloads-manager')")? == true)
                        .then_some(()),
                )
            },
        )?;
        let committed = wait(
            "new saved-page provider UI complete state",
            Duration::from_secs(15),
            || {
                Ok(self.ui_downloads()?.into_iter().find(|row| {
                    row["filePath"] == target.display().to_string() && row["state"] == 2
                }))
            },
        )?;
        let bytes = fs::read(&target)?;
        ensure(
            bytes
                .windows(b"Disposable local page".len())
                .any(|w| w == b"Disposable local page"),
            "Saved page content missing",
        )?;
        save(
            &self.out.join("new-save-provider.json"),
            &json!({"download":committed,"sha256":hash(&bytes)}),
        )?;
        self.checks.push(
            "Actual new-file Save commits exact captured target and completed provider record"
                .into(),
        );
        fs::copy(&target, self.out.join("new-saved-page.html"))?;
        if self.keyboard_route_active {
            Ok(())
        } else {
            self.finish_result()
        }
    }
}
