use super::*;
fn anchored_path(parent: &File) -> JobResult<PathBuf> {
    let path = fs::read_link(format!("/proc/self/fd/{}", parent.as_raw_fd())).map_err(message)?;
    if !path.is_absolute() || path.as_os_str().as_bytes().ends_with(b" (deleted)") {
        return Err("The recovery folder no longer has a reachable path".into());
    }
    Ok(path)
}
fn write_private(parent: &File, name: &str, bytes: &[u8]) -> JobResult<Facts> {
    let mut file = trash::open_at(
        parent.as_raw_fd(),
        OsStr::new(name),
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW,
        0o600,
    )?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(message)?;
    Ok(Facts::from_stat(&trash::stat_fd(&file)?))
}
fn check_roots(path: &Path, expected: [Identity; 3]) -> JobResult<()> {
    let root = trash::directory(libc::AT_FDCWD, path.as_os_str(), true)?;
    let files = trash::directory(root.as_raw_fd(), OsStr::new("files"), true)?;
    let info = trash::directory(root.as_raw_fd(), OsStr::new("info"), true)?;
    if [
        trash::identity(&root)?,
        trash::identity(&files)?,
        trash::identity(&info)?,
    ] != expected
    {
        return Err("The personal Trash folders changed".into());
    }
    Ok(())
}

pub(super) struct Claim<'a> {
    record: &'a Record,
    root_path: PathBuf,
    parent: File,
    root: File,
    files: File,
    info: File,
    roots: [Identity; 3],
    token: String,
    stage_name: String,
    stage: File,
    stage_path: PathBuf,
    original: PathBuf,
    record_facts: Facts,
    recovery_facts: Facts,
    claimed: bool,
    published: bool,
}
mod recovery;
impl<'a> Claim<'a> {
    pub(super) fn begin(
        record: &'a Record,
        root_path: PathBuf,
        admit: &impl Fn() -> JobResult<()>,
    ) -> JobResult<Self> {
        admit()?;
        let parent = trash::directory(libc::AT_FDCWD, record.parent.as_os_str(), false)?;
        if trash::identity(&parent)? != record.identity
            || manifest(&parent, &record.name, record.identity.mount)? != record.manifest
        {
            return Err("The copied destination or its parent changed; Undo kept it".into());
        }
        let (root, files, info, roots) = Self::open_trash(&root_path, record.identity)?;
        let token = uuid()?;
        let stage_name = format!(".lumen-copy-undo-{token}");
        trash::mkdir_at(&root, &stage_name)?;
        let stage = trash::directory(root.as_raw_fd(), OsStr::new(&stage_name), true)?;
        let stage_path = anchored_path(&stage)?;
        let original = record.parent.join(&record.name);
        let info_text = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            quote_path(original.to_str().ok_or("Copy destination is not UTF-8")?),
            unix_date()?
        );
        let record_facts = write_private(&stage, "record.trashinfo", info_text.as_bytes())?;
        let recovery_facts = write_private(&stage,"RECOVERY.txt",format!("Recoverable Copy Undo staging. No automatic deletion is performed.\nOriginal copied destination: {}\nStaged payload: {}\nPlanned Trash payload: {}\nPlanned Trash record: {}\nIf data exists at either payload path, move it back only when the original destination is free. If it is recognized in Trash, use Put Back.\nThe original copy source was never changed.\n",original.display(),stage_path.join("data").display(),anchored_path(&files)?.join(&token).display(),anchored_path(&info)?.join(format!("{token}.trashinfo")).display()).as_bytes())?;
        stage.sync_all().map_err(message)?;
        root.sync_all().map_err(message)?;
        Ok(Self {
            record,
            root_path,
            parent,
            root,
            files,
            info,
            roots,
            token,
            stage_name,
            stage,
            stage_path,
            original,
            record_facts,
            recovery_facts,
            claimed: false,
            published: false,
        })
    }
    fn open_trash(
        root_path: &Path,
        identity: Identity,
    ) -> JobResult<(File, File, File, [Identity; 3])> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root_path)
            .map_err(message)?;
        let root = trash::directory(libc::AT_FDCWD, root_path.as_os_str(), true)?;
        for name in ["files", "info"] {
            if trash::observed(&root, OsStr::new(name)).is_err() {
                trash::mkdir_at(&root, name)?;
            }
        }
        let files = trash::directory(root.as_raw_fd(), OsStr::new("files"), true)?;
        let info = trash::directory(root.as_raw_fd(), OsStr::new("info"), true)?;
        let roots = [
            trash::identity(&root)?,
            trash::identity(&files)?,
            trash::identity(&info)?,
        ];
        if roots
            .iter()
            .any(|value| value.mount != identity.mount || value.dev != identity.dev)
        {
            return Err(
                "Copy Undo requires personal Trash on the same volume; the copy was kept".into(),
            );
        }
        Ok((root, files, info, roots))
    }
    pub(super) fn execute(
        mut self,
        after_claim: impl FnOnce(&Path) -> JobResult<()>,
        admit: impl Fn() -> JobResult<()>,
        report: impl Fn(&Path, &str) -> JobResult<()>,
    ) -> JobResult<Outcome> {
        let result = self.publish(after_claim, admit, &report);
        self.resolve(result, report)
    }
    fn publish(
        &mut self,
        after_claim: impl FnOnce(&Path) -> JobResult<()>,
        admit: impl Fn() -> JobResult<()>,
        report: &impl Fn(&Path, &str) -> JobResult<()>,
    ) -> JobResult<PathBuf> {
        report(
            &self.stage_path.join("RECOVERY.txt"),
            "Copy Undo started. If interrupted, follow this recovery record; no action is automatically replayed.",
        )?;
        if trash::identity(&self.parent)? != self.record.identity
            || manifest(&self.parent, &self.record.name, self.record.identity.mount)?
                != self.record.manifest
        {
            return Err("The copied destination changed before Undo; it was kept".into());
        }
        check_roots(&self.root_path, self.roots)?;
        admit()?;
        trash::rename_exact(&self.record.name, &self.parent, "data", &self.stage)?;
        self.claimed = true;
        self.parent.sync_all().map_err(message)?;
        self.stage.sync_all().map_err(message)?;
        after_claim(&self.stage_path)?;
        self.finish_publication(report)
    }
    fn finish_publication(
        &mut self,
        report: &impl Fn(&Path, &str) -> JobResult<()>,
    ) -> JobResult<PathBuf> {
        if !same_after_rename(
            &self.record.manifest,
            &manifest(&self.stage, "data", self.record.identity.mount)?,
        ) {
            return Err("The staged copy changed; its recoverable contents were kept".into());
        }
        check_roots(&self.root_path, self.roots)?;
        trash::rename_exact("data", &self.stage, &self.token, &self.files)?;
        self.published = true;
        trash::rename_exact(
            "record.trashinfo",
            &self.stage,
            &format!("{}.trashinfo", self.token),
            &self.info,
        )?;
        self.files.sync_all().map_err(message)?;
        self.info.sync_all().map_err(message)?;
        self.root.sync_all().map_err(message)?;
        check_roots(&self.root_path, self.roots)?;
        let path = anchored_path(&self.files)?.join(&self.token);
        report(
            &path,
            "Copy undone. The copied item is in Trash; use Put Back to restore it.",
        )?;
        Ok(path)
    }
}
