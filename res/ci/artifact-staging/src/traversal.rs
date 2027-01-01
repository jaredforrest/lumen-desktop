use super::{
    AsRawFd, CString, FileTypeExt, FromRawFd, Limits, MetadataExt, OsStr, OsStrExt, OsString, Path,
    Read, Report, Result, fs, io,
};
pub(super) fn open_child(parent: &fs::File, name: &OsStr, flags: i32) -> io::Result<fs::File> {
    let name = CString::new(name.as_bytes())?;
    // SAFETY: parent and the C name live through openat. Supply a mode even if creation flags are added.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK,
            0o600u32,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a fresh nonnegative descriptor and this File takes sole ownership.
    Ok(unsafe { fs::File::from_raw_fd(fd) })
}
pub(super) fn read_names(
    directory: &fs::File,
    limits: Limits,
    report: &mut Report,
) -> Result<Vec<OsString>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(format!("/proc/self/fd/{}", directory.as_raw_fd()))? {
        report.entries += 1;
        if report.entries > limits.entries {
            return Err("Artifact traversal entry budget exceeded".into());
        }
        names.push(entry?.file_name());
    }
    names.sort();
    Ok(names)
}
pub(super) fn copy_bounded(
    source: &mut impl Read,
    target: &mut impl io::Write,
    remaining: u64,
) -> Result<u64> {
    let copied = io::copy(&mut source.take(remaining + 1), target)?;
    if copied > remaining {
        return Err("Artifact byte budget exceeded during copy".into());
    }
    Ok(copied)
}
pub(super) struct Stage<'a> {
    pub(super) directory: &'a Path,
    pub(super) limits: Limits,
    pub(super) report: Report,
}

impl Stage<'_> {
    pub(super) fn walk(
        &mut self,
        parent: &fs::File,
        name: &OsStr,
        relative: &Path,
        depth: usize,
    ) -> Result<()> {
        if depth > self.limits.depth {
            return Err("Artifact traversal budget exceeded".into());
        }
        let identity = open_child(parent, name, libc::O_PATH)?;
        let metadata = identity.metadata()?;
        let kind = metadata.file_type();
        if kind.is_dir() {
            let directory = open_child(parent, name, libc::O_RDONLY | libc::O_DIRECTORY)?;
            let current = directory.metadata()?;
            if current.dev() != metadata.dev() || current.ino() != metadata.ino() {
                return Err("Artifact directory changed during staging".into());
            }
            let children = read_names(&directory, self.limits, &mut self.report)?;
            for child in children {
                self.walk(&directory, &child, &relative.join(&child), depth + 1)?;
            }
        } else if kind.is_file() {
            self.copy_file(parent, name, relative, &metadata)?;
        } else {
            record_skip(kind, relative, self.limits, &mut self.report)?;
        }
        Ok(())
    }
    fn copy_file(
        &mut self,
        parent: &fs::File,
        name: &OsStr,
        relative: &Path,
        metadata: &fs::Metadata,
    ) -> Result<()> {
        let limits = self.limits;
        let report = &mut self.report;
        if report.files >= limits.files.saturating_sub(2)
            || metadata.len()
                > limits
                    .bytes
                    .saturating_sub(report.bytes.saturating_add(report.metadata_bytes))
        {
            return Err(format!("Artifact file/byte budget exceeded at {relative:?}").into());
        }
        let target = self.directory.join(relative);
        fs::create_dir_all(target.parent().ok_or("Artifact has no parent")?)?;
        let mut source = open_child(parent, name, libc::O_RDONLY)?;
        let current = source.metadata()?;
        if !current.is_file() || current.dev() != metadata.dev() || current.ino() != metadata.ino()
        {
            return Err("Artifact file changed during staging".into());
        }
        let mut target = fs::File::create(target)?;
        let copied = copy_bounded(
            &mut source,
            &mut target,
            limits
                .bytes
                .saturating_sub(report.bytes.saturating_add(report.metadata_bytes)),
        )?;
        target.set_permissions(metadata.permissions())?;
        report.files += 1;
        report.bytes += copied;
        Ok(())
    }
}
fn record_skip(
    kind: fs::FileType,
    relative: &Path,
    limits: Limits,
    report: &mut Report,
) -> Result<()> {
    let name = match kind {
        k if k.is_symlink() => "symlink",
        k if k.is_socket() => "socket",
        k if k.is_fifo() => "fifo",
        k if k.is_block_device() => "block-device",
        k if k.is_char_device() => "character-device",
        _ => "other",
    };
    let record = format!("{name}\t{relative:?}");
    let size = record.len() as u64 + 1;
    if size
        > limits
            .bytes
            .saturating_sub(report.bytes.saturating_add(report.metadata_bytes))
    {
        return Err("Artifact manifest byte budget exceeded".into());
    }
    report.metadata_bytes += size;
    report.skipped.push(record);
    Ok(())
}
