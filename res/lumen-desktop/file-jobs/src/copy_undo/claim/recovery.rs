use super::{Claim, JobResult, OsStr, Outcome, Path, PathBuf, File, AsRawFd, OsStrExt, fs, message, trash};
pub(super) fn anchored_path(parent: &File) -> JobResult<PathBuf> {
    let path = fs::read_link(format!("/proc/self/fd/{}", parent.as_raw_fd())).map_err(message)?;
    if !path.is_absolute() || path.as_os_str().as_bytes().ends_with(b" (deleted)") {
        return Err("The recovery folder no longer has a reachable path".into());
    }
    Ok(path)
}

impl Claim<'_> {
    pub(super) fn resolve(
        &self,
        item: JobResult<PathBuf>,
        report: impl Fn(&Path, &str) -> JobResult<()>,
    ) -> JobResult<Outcome> {
        match item {
            Ok(path) => {
                self.cleanup(false);
                Ok(Outcome::Complete(path))
            }
            Err(error) if !self.claimed => {
                if report(&self.original,
                    &format!("Copy Undo stopped before claiming an item: {error}. The copied destination was kept."))
                    .is_err() {return Err(format!("{error}. Copy Undo recovery details remain at {}.",
                            anchored_path(&self.stage).map(|path|path.join("RECOVERY.txt").display().to_string())
                            .unwrap_or_else(|_|"an unverified recovery location".into())));}
                self.cleanup(true);
                Err(error)
            }
            Err(error) => self.recover(error, report),
        }
    }
    fn cleanup(&self, remove_record: bool) {
        if remove_record {
            let _ = trash::remove_at(&self.stage, "record.trashinfo", self.record_facts, false);
        }
        let _ = trash::remove_at(&self.stage, "RECOVERY.txt", self.recovery_facts, false);
        if let Ok(facts) = trash::observed(&self.root, OsStr::new(&self.stage_name)) {
            let _ = trash::remove_at(&self.root, &self.stage_name, facts.0, true);
        }
    }
    fn recover(
        &self,
        error: String,
        report: impl Fn(&Path, &str) -> JobResult<()>,
    ) -> JobResult<Outcome> {
        // A failed post-claim path never recursively removes data or
        // overwrites a replacement at the original destination.
        if !self.published
            && trash::rename_exact("data", &self.stage, &self.record.name, &self.parent).is_ok()
        {
            let _ = self.parent.sync_all();
            let _ = self.stage.sync_all();
            let returned = match anchored_path(&self.parent) {
                Ok(path) => path.join(&self.record.name),
                Err(path_error) => {
                    return Ok(Outcome::Preserved {
                        path: None,
                        error: format!(
                            "{error}. The item was returned to its held original parent, but its reachable path could not be verified: {path_error}. No automatic deletion or retry is performed."
                        ),
                    });
                }
            };
            if report(&returned,
                &format!("Copy Undo stopped: {error}. The staged item was returned without overwriting anything."))
                .is_err() {
                return Ok(Outcome::Refused(
                        format!("{error}. The staged item was returned to {}; recovery details remain at {}.",
                        returned.display(),
                        anchored_path(&self.stage).map(|path|path.join("RECOVERY.txt").display().to_string())
                        .unwrap_or_else(|_|"an unverified recovery location".into()))));}
            self.cleanup(true);
            return Ok(Outcome::Refused(format!(
                "Copy Undo stopped: {error}. The staged item was returned without replacing anything at {}.",
                returned.display()
            )));
        }
        let path = if self.published {
            anchored_path(&self.files).map(|path| path.join(&self.token))
        } else {
            anchored_path(&self.stage).map(|path| path.join("data"))
        };
        let (path, location) = match path {
            Ok(path) => (Some(path), "Use the reported recovery path.".to_string()),
            Err(reason) => (
                None,
                format!(
                    "The held recovery directory remains owned, but its reachable path cannot be verified: {reason}. Inspect personal Trash and retained recovery metadata before taking action."
                ),
            ),
        };
        Ok(Outcome::Preserved {
            path,
            error: format!(
                "Copy Undo stopped: {error}. Recoverable contents were kept; {location} No automatic retry or deletion was attempted."
            ),
        })
    }
}
