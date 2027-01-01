use super::{
    AsRawFd, File, Identity, Inner, JobResult, OsStr, Trash, directory, identity, name, stat_fd,
};
impl Trash {
    pub(super) fn recovery(&self, inner: &mut Inner, root: &File, create: bool) -> JobResult<File> {
        let current = identity(root)?;
        if inner
            .root_identity
            .is_some_and(|previous| previous != current)
        {
            return Err("The personal Trash root changed".into());
        }
        let root_mount = current.mount;
        inner.root_identity = Some(current);
        if create {
            let name = name(OsStr::new(".lumen-deletion"))?;
            // SAFETY: root remains open and the directory name is a terminated component.
            if unsafe { libc::mkdirat(root.as_raw_fd(), name.as_ptr(), 0o700) } == 0 {
                root.sync_all().map_err(|error| error.to_string())?;
            } else if std::io::Error::last_os_error().raw_os_error() != Some(libc::EEXIST) {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        let recovery = directory(root.as_raw_fd(), OsStr::new(".lumen-deletion"), true)?;
        let info = stat_fd(&recovery)?;
        let current = identity(&recovery)?;
        if info.st_mode & 0o077 != 0 || current.mount != root_mount {
            return Err("Trash recovery directory must be private and on the same mount".into());
        }
        if inner
            .recovery_identity
            .is_some_and(|previous| previous != current)
        {
            return Err("The Trash recovery directory changed".into());
        }
        inner.recovery_identity = Some(current);
        Ok(recovery)
    }

    pub(super) fn roots(
        &self,
        inner: &mut Inner,
        expected: Option<[Identity; 3]>,
    ) -> JobResult<(File, File, File, [Identity; 3])> {
        let root = directory(libc::AT_FDCWD, self.root.as_os_str(), true)?;
        let files = directory(root.as_raw_fd(), OsStr::new("files"), true)?;
        let info = directory(root.as_raw_fd(), OsStr::new("info"), true)?;
        let values = [identity(&root)?, identity(&files)?, identity(&info)?];
        if let Some(previous) = inner.root_identity {
            if previous != values[0] {
                return Err("The personal Trash root changed".into());
            }
        }
        inner.root_identity = Some(values[0]);
        if values[1].mount != values[0].mount || values[2].mount != values[0].mount {
            return Err("Trash directories on separate mounts are unsupported".into());
        }
        if expected.is_some_and(|expected| expected != values) {
            return Err("The personal Trash location changed".into());
        }
        Ok((root, files, info, values))
    }
}
