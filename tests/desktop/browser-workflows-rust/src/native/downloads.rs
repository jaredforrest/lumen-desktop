use super::*;

impl Native {
    pub(super) fn downloads(&mut self) -> Result<()> {
        let running = self.gated_transfer()?;
        let target = self.downloads.join("fixture-fixed.bin");
        self.pause_and_resume(&running, &target)?;
        let complete = self.complete_transfer(&target)?;
        let digest = crate::server::digest();
        let cancelled = self.cancel_transfer(&target, &digest)?;
        save(
            &self.out.join("download-outcomes.json"),
            &json!({"running":running,"complete":complete,"cancelled":cancelled,
                    "server":self.server.as_ref().unwrap().snapshot(),"completeSha256":digest}),
        )?;
        self.finish_result()
    }
    pub(super) fn gated_transfer(&mut self) -> Result<Value> {
        self.begin_download("fixed")?;
        self.navigate("brave://downloads")?;
        wait("actual downloads manager", Duration::from_secs(15), || {
            Ok(
                (self.evaluate("!!document.querySelector('downloads-manager')")? == true)
                    .then_some(()),
            )
        })?;
        let running = wait(
            "independent actual running download",
            Duration::from_secs(15),
            || self.download_row("fixed", 0),
        )?;
        let target = self.downloads.join("fixture-fixed.bin");
        ensure(!target.exists(), "Gated transfer completed early")?;
        ensure(
            fs::read_dir(&self.downloads)?
                .filter_map(|row| row.ok())
                .any(|row| row.file_name().to_string_lossy().ends_with(".crdownload")),
            "Missing partial transfer",
        )?;
        ensure(
            self.server
                .as_ref()
                .ok_or("server")?
                .snapshot()
                .iter()
                .all(|row| row["complete"] != true),
            "Gated response finished early",
        )?;
        self.wait_capture(
            &Self::download_control(&running["id"], "#content")?,
            "download-running.png",
            None,
            None,
        )?;
        self.checks.push("Independent gated download is genuinely running with partial file and no completed target"
                .into());
        Ok(running)
    }
    pub(super) fn pause_and_resume(&mut self, running: &Value, target: &Path) -> Result<()> {
        self.download_action(&running["id"], "#pause-or-resume")?;
        wait("actual paused download", Duration::from_secs(15), || {
            self.download_row("fixed", 3)
        })?;
        ensure(!target.exists(), "Paused transfer completed")?;
        self.wait_capture(
            &Self::download_control(&running["id"], "#content")?,
            "download-paused.png",
            None,
            None,
        )?;
        self.download_action(&running["id"], "#pause-or-resume")?;
        wait("actual resumed download", Duration::from_secs(15), || {
            self.download_row("fixed", 0)
        })?;
        self.checks.push(
            "Captured native download overflow actions pause and resume the same provider identity"
                .into(),
        );
        Ok(())
    }
    pub(super) fn complete_transfer(&mut self, target: &Path) -> Result<Value> {
        self.server.as_ref().ok_or("server")?.gate("fixed")?.open();
        let complete = wait(
            "actual completed independent download",
            Duration::from_secs(15),
            || self.download_row("fixed", 2),
        )?;
        let digest = crate::server::digest();
        wait(
            "complete download exact bytes",
            Duration::from_secs(15),
            || Ok((target.exists() && hash(&fs::read(&target)?) == digest).then_some(())),
        )?;
        ensure(
            !fs::read_dir(&self.downloads)?
                .filter_map(|row| row.ok())
                .any(|row| row.file_name().to_string_lossy().ends_with(".crdownload")),
            "Partial transfer remained",
        )?;
        self.wait_capture(
            &Self::download_control(&complete["id"], "#content")?,
            "download-complete.png",
            None,
            None,
        )?;
        self.checks.push(
            "Independent download completion requires provider complete plus exact whole-file hash and no partial"
                .into());
        Ok(complete)
    }
    fn begin_second_transfer(&mut self) -> Result<()> {
        let page = format!("{}/page", self.server.as_ref().ok_or("server")?.origin());
        self.navigate(&page)?;
        self.wait_eval(
            "document.title",
            json!("Fixture browser workflow"),
            "return to local page",
        )?;
        self.begin_download("cancel")?;
        self.navigate("brave://downloads")?;
        Ok(())
    }
    pub(super) fn cancel_transfer(&mut self, target: &Path, digest: &str) -> Result<Value> {
        self.begin_second_transfer()?;
        let cancel = wait(
            "second independent running download",
            Duration::from_secs(15),
            || self.download_row("cancel", 0),
        )?;
        self.download_action(&cancel["id"], "#cancel")?;
        let cancelled = wait(
            "actual cancelled provider row",
            Duration::from_secs(15),
            || self.download_row("cancel", 1),
        )?;
        self.server.as_ref().ok_or("server")?.gate("cancel")?.open();
        wait("cancelled partial cleanup", Duration::from_secs(15), || {
            Ok((!fs::read_dir(&self.downloads)?
                .filter_map(|row| row.ok())
                .any(|row| row.file_name().to_string_lossy().ends_with(".crdownload")))
            .then_some(()))
        })?;
        ensure(
            !self.downloads.join("fixture-cancel.bin").exists(),
            "Cancelled transfer wrote final target",
        )?;
        ensure(
            hash(&fs::read(&target)?) == digest,
            "Completed neighbor changed",
        )?;
        self.wait_capture(
            &Self::download_control(&cancelled["id"], "#content")?,
            "download-cancelled.png",
            None,
            None,
        )?;
        self.checks.push(
            "Captured Cancel affects only second transfer and removes its partial without changing completed neighbor"
                .into());
        Ok(cancelled)
    }
}
