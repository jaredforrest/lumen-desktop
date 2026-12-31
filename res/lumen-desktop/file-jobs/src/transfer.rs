use super::{
    BTreeMap, JobResult, Jobs, MetadataExt, Path, PathBuf, PermissionsExt,
    Signature, Transfer, copy_undo, fs, make_writable, move_exact, preserve_times, signature,
    snapshot, snapshot_metadata, sync_directory, sync_tree, uuid,
};
mod destination;
use destination::destination_for;
impl Jobs {
    pub(super) fn transfer(
        &self,
        id: &str,
        source: &Path,
        destination: &Path,
        moving: bool,
        conflict: &str,
    ) -> JobResult<PathBuf> {
        self.transfer_captured(id, source, destination, moving, conflict, false)
            .map(|value| value.destination)
    }
    pub(super) fn transfer_captured(
        &self,
        id: &str,
        source: &Path,
        destination: &Path,
        moving: bool,
        conflict: &str,
        capture_undo: bool,
    ) -> JobResult<Transfer> {
        let (parent, dst) = destination_for(source, destination, moving, conflict)?;
        let (before, observed) =
            snapshot_metadata(source).map_err(|error| format!("source snapshot: {error}"))?;
        if moving {
            match move_exact(source, &dst) {
                Ok(()) => {
                    sync_directory(dst.parent().ok_or("Invalid destination")?)?;
                    if source.parent() != dst.parent() {
                        sync_directory(source.parent().ok_or("Invalid source")?)?;
                    }
                    return Ok(Transfer {
                        destination: dst,
                        undo: None,
                        warning: None,
                    });
                }
                Err(error) if error.raw_os_error() == Some(libc::EXDEV) => (),
                Err(error) => return Err(error.to_string()),
            }
        }
        let staging = parent.join(format!(".lumen-copy-{}", uuid()?));
        fs::create_dir(&staging).map_err(|error| error.to_string())?;
        let result = self.stage_copy(
            id,
            source,
            &dst,
            &parent,
            &staging,
            &before,
            &observed,
            moving,
            capture_undo,
        );
        make_writable(&staging);
        let _ = fs::remove_dir_all(staging);
        result
    }

    fn stage_copy(
        &self,
        id: &str,
        source: &Path,
        dst: &Path,
        parent: &Path,
        staging: &Path,
        before: &BTreeMap<PathBuf, Signature>,
        observed: &BTreeMap<PathBuf, fs::Metadata>,
        moving: bool,
        capture_undo: bool,
    ) -> JobResult<Transfer> {
        let mut undo_record = None;
        let mut undo_warning = None;
        let partial = staging.join("item");
        self.copy(id, source, &partial, observed)
            .map_err(|error| format!("copy: {error}"))?;
        self.check(id)?;
        check_copy(source, before, moving, &partial)?;
        if capture_undo {
            match copy_undo::Record::for_publication(&partial, &dst) {
                Ok(record) => undo_record = Some(record),
                Err(error) => {
                    undo_warning = Some(format!("Copy completed; Undo unavailable: {error}"))
                }
            }
        }
        self.check(id)?;
        self.publish_copy(id, &partial, dst, parent)?;
        if moving {
            remove_source(source, before)?;
        }
        if let Some(record) = undo_record.take() {
            match record.published() {
                Ok(record) => undo_record = Some(record),
                Err(error) => {
                    undo_warning = Some(format!("Copy completed; Undo unavailable: {error}"))
                }
            }
        }
        Ok(Transfer {
            destination: dst.to_owned(),
            undo: undo_record.take(),
            warning: undo_warning.take(),
        })
    }
    fn publish_copy(&self, id: &str, partial: &Path, dst: &Path, parent: &Path) -> JobResult<()> {
        // Some filesystems refuse to rename a directory whose final mode
        // has no owner write bit. Keep the staging root writable through
        // publication, then restore its observed metadata at the target.
        let published_metadata =
            fs::symlink_metadata(&partial).map_err(|error| error.to_string())?;
        let restore_mode = if published_metadata.is_dir() && published_metadata.mode() & 0o200 == 0
        {
            fs::set_permissions(
                &partial,
                fs::Permissions::from_mode(published_metadata.mode() & 0o7777 | 0o200),
            )
            .map_err(|error| format!("prepare publish: {error}"))?;
            Some(published_metadata.mode() & 0o7777)
        } else {
            None
        };
        self.check(id)?;
        move_exact(&partial, &dst).map_err(|error| format!("publish: {error}"))?;
        if let Some(mode) = restore_mode {
            fs::set_permissions(&dst, fs::Permissions::from_mode(mode))
                .map_err(|error| format!("restore mode: {error}"))?;
            preserve_times(&dst, &published_metadata)
                .map_err(|error| format!("restore times: {error}"))?;
        }
        sync_directory(&parent).map_err(|error| format!("sync parent: {error}"))?;
        Ok(())
    }
}
fn remove_source(source: &Path, before: &BTreeMap<PathBuf, Signature>) -> JobResult<()> {
    if *before != snapshot(source)? {
        return Err("Source changed; both source and completed destination were kept".into());
    }
    let mut entries: Vec<_> = before.iter().collect();
    entries.sort_by_key(|(path, _)| std::cmp::Reverse(path.components().count()));
    for (path, expected) in entries {
        let current = signature(path)?;
        if expected.mode & libc::S_IFMT == libc::S_IFDIR {
            if (current.dev, current.ino, current.mode)
                != (expected.dev, expected.ino, expected.mode)
            {
                return Err("Source directory changed; remaining source data was kept".into());
            }
            fs::remove_dir(path).map_err(|error| error.to_string())?;
        } else {
            if current != *expected {
                return Err("Source changed; remaining source data was kept".into());
            }
            fs::remove_file(path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}
fn check_copy(
    source: &Path,
    before: &BTreeMap<PathBuf, Signature>,
    moving: bool,
    partial: &Path,
) -> JobResult<()> {
    if *before != snapshot(source).map_err(|error| format!("source recheck: {error}"))? {
        return Err(
            "Source changed during copying; source was kept and partial output discarded".into(),
        );
    }
    if moving {
        sync_tree(partial)?;
    }
    Ok(())
}
