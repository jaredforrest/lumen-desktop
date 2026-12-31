//! Exclusive descriptor-anchored publication for Linux document providers.
#[cfg(target_os = "linux")]
mod native {
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fn identity(info: &fs::Metadata) -> (u64, u64) { (info.dev(), info.ino()) }
    #[derive(PartialEq)]
    struct EntryFacts { identity: (u64, u64), size: u64, modified: (i64, i64), changed: (i64, i64), mode: u32,
        owner: (u32, u32) }
    impl EntryFacts {
        fn from(info: &fs::Metadata) -> Self { Self { identity: identity(info), size: info.len(),
                modified: (info.mtime(), info.mtime_nsec()), changed: (info.ctime(), info.ctime_nsec()),
                mode: info.mode(), owner: (info.uid(), info.gid()) } }
    }
    struct CapturedEntry { handle: File, facts: EntryFacts }
    pub(super) struct Captured { directory: File, entry: Option<CapturedEntry> }
    fn entry(path: &Path) -> io::Result<Option<EntryFacts>> {
        match fs::symlink_metadata(path) { Ok(info) => Ok(Some(EntryFacts::from(&info))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None), Err(error) => Err(error) }
    }
    fn open_parent(path: &Path) -> io::Result<File> { OpenOptions::new().read(true).custom_flags(0o200000).open(path) }
    pub(super) fn capture(path: &Path) -> io::Result<Captured> {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = path.file_name().ok_or_else(|| io::Error::other("A document filename is required"))?;
        let directory = open_parent(parent)?;
        let target = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd())).join(name);
        // O_PATH|O_NOFOLLOW retains an entry identity without read-opening a FIFO or device.
        let entry = match OpenOptions::new().read(true).custom_flags(0o10000000 | 0o400000).open(&target) {
            Ok(handle) => {
                let info = handle.metadata()?;
                if !info.is_file() && !info.file_type().is_symlink() {
                    return Err(io::Error::other("A confirmed output must be a regular file or a file link")); }
                Some(CapturedEntry { facts: EntryFacts::from(&info), handle })
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if identity(&fs::metadata(parent)?) != identity(&directory.metadata()?) {
            return Err(io::Error::other("The output directory changed")); }
        Ok(Captured { directory, entry })
    }
    impl Captured {
        fn validate(&self, directory: &File, target: &Path) -> io::Result<()> {
            if identity(&directory.metadata()?) != identity(&self.directory.metadata()?) {
                return Err(io::Error::other("The confirmed output directory changed")); }
            let expected = self.entry.as_ref().map(|value| &value.facts);
            if let Some(value) = &self.entry {
                if EntryFacts::from(&value.handle.metadata()?) != value.facts {
                    return Err(io::Error::other("The confirmed output file changed")); }
            }
            if entry(target)?.as_ref() != expected {
                return Err(io::Error::other("The confirmed output file changed")); }
            Ok(())
        }
    }
    fn owns(path: &Path, expected: (u64, u64)) -> bool {
        fs::symlink_metadata(path).is_ok_and(|info| info.is_file() && identity(&info) == expected)
    }
    pub(super) fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
        publish_with(path, bytes, |_| Ok(()))
    }
    pub(super) fn publish_captured(path: &Path, bytes: &[u8], captured: &Captured) -> io::Result<()> {
        publish_checked(path, bytes, Some(captured), |_| Ok(()))
    }
    fn publish_with(path: &Path, bytes: &[u8], before_commit: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        publish_checked(path, bytes, None, before_commit)
    }
    fn reserve(anchored: &Path) -> io::Result<(PathBuf, File)> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
        for _ in 0..32 {
            let temporary = anchored.join(format!(".lumen-save-{}-{stamp}-{}", std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)));
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary) {
                Ok(file) => return Ok((temporary, file)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("Unable to reserve an exclusive output file"))
    }

    fn anchor_output(parent: &Path) -> io::Result<(File, fs::Metadata, PathBuf)> {
        // Linux UAPI O_DIRECTORY on the supported x86_64 target rejects FIFOs before opening.
        let directory = open_parent(parent)?;
        let parent_info = directory.metadata()?;
        if !parent_info.is_dir() { return Err(io::Error::other("The output parent is not a directory")); }
        let anchored = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()));
        Ok((directory, parent_info, anchored))
    }

    fn write_staged(file: &mut File, bytes: &[u8], permissions: Option<fs::Permissions>) -> io::Result<()> {
        file.write_all(bytes)?;
        if let Some(permissions) = permissions { file.set_permissions(permissions)?; }
        file.sync_all()
    }

    fn publish_checked(path: &Path, bytes: &[u8], captured: Option<&Captured>,
        before_commit: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = path.file_name().ok_or_else(|| io::Error::other("A document filename is required"))?;
        let (directory, parent_info, anchored) = anchor_output(parent)?;
        let target = anchored.join(name);
        if let Some(captured) = captured { captured.validate(&directory, &target)?; }
        let permissions = fs::symlink_metadata(&target).ok().filter(|info| info.is_file()).map(
            |info| info.permissions());
        let (temporary, mut file) = reserve(&anchored)?;
        let owned = identity(&file.metadata()?);
        let result = (|| {
            write_staged(&mut file, bytes, permissions)?;
            before_commit(&temporary)?;
            if !owns(&temporary, owned) { return Err(io::Error::other("The reserved output file changed")); }
            if identity(&fs::metadata(parent)?) != identity(&parent_info) {
                return Err(io::Error::other("The output directory changed")); }
            if let Some(captured) = captured { captured.validate(&directory, &target)?; }
            fs::rename(&temporary, &target)
        })();
        if result.is_err() && owns(&temporary, owned) { let _ = fs::remove_file(&temporary); }
        result
    }
    #[cfg(test)]
    mod tests {
        include!("atomic_output_tests.rs");
    }
}

/// A selected output entry held across a provider confirmation. Facts are private.
pub struct CapturedOutput {
    path: std::path::PathBuf,
    #[cfg(target_os = "linux")]
    captured: native::Captured,
}
impl CapturedOutput { pub fn path(&self) -> &std::path::Path { &self.path } }
pub fn capture_output(path: &std::path::Path) -> Result<CapturedOutput, String> {
    #[cfg(target_os = "linux")]
    { native::capture(path).map(|captured| CapturedOutput { path: path.to_owned(), captured }).map_err(
            |error| format!("{}: {error}", path.display())) }
    #[cfg(not(target_os = "linux"))]
    { Err(format!("{}: confirmed filesystem output is not supported on this platform", path.display())) }
}
pub fn write_captured(output: &CapturedOutput, bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    { native::publish_captured(&output.path, bytes, &output.captured).map_err(|error| format!("{}: {error}",
                output.path.display())) }
    #[cfg(not(target_os = "linux"))]
    { let _=bytes; Err(format!("{}: confirmed filesystem output is not supported on this platform",
                output.path.display())) }
}

pub(crate) fn write(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    { native::publish(path, bytes).map_err(|error| format!("{}: {error}", path.display())) }
    #[cfg(not(target_os = "linux"))]
    { let _=bytes; Err(format!("{}: saving files is not supported on this platform",path.display())) }
}
