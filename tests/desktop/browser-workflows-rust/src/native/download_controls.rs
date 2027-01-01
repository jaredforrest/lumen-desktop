use super::*;

impl Native {
    pub(super) fn download_control(identity: &Value, selector: &str) -> Result<String> {
        Ok(format!(
            "(Array.from(document.querySelector('downloads-manager').shadowRoot.querySelectorAll('downloads-item'))\
            .find(item=>item.data.id==={})).shadowRoot.querySelector({})",
            serde_json::to_string(identity)?,
            serde_json::to_string(selector)?
        ))
    }
    pub(super) fn download_row(&mut self, name: &str, state: i64) -> Result<Option<Value>> {
        Ok(self
            .ui_downloads()?
            .into_iter()
            .find(|row| row["fileName"] == format!("fixture-{name}.bin") && row["state"] == state))
    }
    pub(super) fn begin_download(&mut self, name: &str) -> Result<()> {
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.click_page(&format!("#{name}"))?;
        let chooser = self.wait_window(
            |row| !existing.contains(&row["id"]),
            "actual independent download target chooser",
        )?;
        ensure(
            chooser["lumen_relationships"]["parent"] == self.main["id"],
            "Download chooser parent wrong",
        )?;
        self.capture(&format!("download-{name}-chooser.png"))?;
        let target = self.downloads.join(format!("fixture-{name}.bin"));
        self.choose_path(&target, &chooser, false)?;
        wait(
            "download target chooser acceptance",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != chooser["id"])
                    .then_some(()))
            },
        )
    }
    pub(super) fn download_action(&mut self, identity: &Value, selector: &str) -> Result<()> {
        self.click_expression(
            &Self::download_control(identity, "#more-actions")?,
            None,
            None,
        )?;
        self.click_expression(&Self::download_control(identity, selector)?, None, None)
    }
}
