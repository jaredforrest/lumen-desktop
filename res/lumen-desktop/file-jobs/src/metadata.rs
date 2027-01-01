use super::{
    BTreeMap, CString, File, JobResult, MetadataExt, OpenOptions, OpenOptionsExt, OsStrExt, Path,
    PathBuf, PermissionsExt, Signature, fs,
};
pub(super) fn signature(path: &Path) -> JobResult<Signature> {
    let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    Ok(metadata_signature(&info))
}

pub(super) fn metadata_signature(info: &fs::Metadata) -> Signature {
    Signature {
        dev: info.dev(),
        ino: info.ino(),
        mode: info.mode(),
        size: info.size(),
        mtime_sec: info.mtime(),
        mtime_ns: info.mtime_nsec(),
    }
}

pub(super) fn snapshot(root: &Path) -> JobResult<BTreeMap<PathBuf, Signature>> {
    snapshot_metadata(root).map(|(signatures, _)| signatures)
}

pub(super) fn snapshot_metadata(
    root: &Path,
) -> JobResult<(
    BTreeMap<PathBuf, Signature>,
    BTreeMap<PathBuf, fs::Metadata>,
)> {
    let mut result = BTreeMap::new();
    let mut metadata = BTreeMap::new();
    fn visit(
        path: &Path,
        result: &mut BTreeMap<PathBuf, Signature>,
        metadata: &mut BTreeMap<PathBuf, fs::Metadata>,
    ) -> JobResult<()> {
        let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
        let state = metadata_signature(&info);
        let directory = state.mode & libc::S_IFMT == libc::S_IFDIR;
        result.insert(path.to_path_buf(), state);
        // Capture times before enumerating: readdir can update directory atime.
        metadata.insert(path.to_path_buf(), info);
        if directory {
            for child in fs::read_dir(path).map_err(|error| error.to_string())? {
                visit(
                    &child.map_err(|error| error.to_string())?.path(),
                    result,
                    metadata,
                )?;
            }
        }
        Ok(())
    }
    visit(root, &mut result, &mut metadata)?;
    Ok((result, metadata))
}

pub(super) fn move_exact(source: &Path, destination: &Path) -> std::io::Result<()> {
    let source = CString::new(source.as_os_str().as_bytes())?;
    let destination = CString::new(destination.as_os_str().as_bytes())?;
    // SAFETY: Both paths are terminated and held until the no-replace rename returns.
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result != 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(super) fn copy_tag_metadata(source: &Path, destination: &Path) -> JobResult<()> {
    let name = c"user.lumen.tags.v1";
    let source = CString::new(source.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    let destination =
        CString::new(destination.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    let mut raw = [0_u8; 4097];
    // SAFETY: Both names are terminated and raw supplies exactly the advertised capacity.
    let size = unsafe {
        libc::lgetxattr(
            source.as_ptr(),
            name.as_ptr(),
            raw.as_mut_ptr().cast(),
            raw.len(),
        )
    };
    if size < 0 {
        let error = std::io::Error::last_os_error();
        if matches!(
            error.raw_os_error(),
            Some(libc::ENODATA) | Some(libc::ENOTSUP)
        ) {
            return Ok(());
        }
        return Err(error.to_string());
    }
    if size as usize > 4096 {
        return Err("Tag metadata exceeds its size limit".into());
    }
    // SAFETY: The successful read returned at most raw.len() bytes and both names are live.
    if unsafe {
        libc::lsetxattr(
            destination.as_ptr(),
            name.as_ptr(),
            raw.as_ptr().cast(),
            size as usize,
            0,
        )
    } != 0
    {
        return Err(format!(
            "Destination cannot preserve colour tags; source data was kept: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

pub(super) fn sync_directory(path: &Path) -> JobResult<()> {
    let directory = File::open(path).map_err(|error| error.to_string())?;
    directory.sync_all().map_err(|error| error.to_string())
}

pub(super) fn sync_tree(path: &Path) -> JobResult<()> {
    let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if info.file_type().is_symlink() {
        return Ok(());
    }
    if info.is_dir() {
        for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
            sync_tree(&entry.map_err(|error| error.to_string())?.path())?;
        }
        sync_directory(path)
    } else {
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .and_then(|file| file.sync_all())
            .map_err(|error| error.to_string())
    }
}

pub(super) fn preserve_times(path: &Path, info: &fs::Metadata) -> JobResult<()> {
    let times = fs::FileTimes::new()
        .set_accessed(info.accessed().map_err(|error| error.to_string())?)
        .set_modified(info.modified().map_err(|error| error.to_string())?);
    File::open(path)
        .map_err(|error| error.to_string())?
        .set_times(times)
        .map_err(|error| error.to_string())
}

pub(super) fn make_writable(path: &Path) {
    if !path.exists() {
        return;
    }
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                make_writable(&entry.path());
            }
        }
    }
}
