use super::{
    AsRawFd, DirBuilderExt, File, MetadataExt, ObservationStore, OpenOptions,
    OpenOptionsExt, Path, PathBuf, RecoveryLease, Result, fs,
};
impl ObservationStore {
    pub fn new(runtime: &Path, epoch: &str, boot_id: &str) -> Result<Self> {
        scope(epoch, boot_id)?;
        let directory = storage(runtime)?;
        let lock = lease(&directory, epoch)?;
        Ok(Self {
            directory,
            epoch: epoch.into(),
            boot_id: boot_id.into(),
            lock,
            previous: None,
            warning: String::new(),
        })
    }
    pub(super) fn path(&self) -> PathBuf {
        self.directory.join(format!("{}.json", self.epoch))
    }
    pub fn invalidate(&mut self) -> Result<()> {
        match fs::remove_file(self.path()) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.to_string()),
        };
        self.previous = None;
        self.sync_directory()
    }
    pub(super) fn sync_directory(&self) -> Result<()> {
        File::open(&self.directory)
            .map_err(|error| error.to_string())?
            .sync_all()
            .map_err(|error| error.to_string())
    }
    pub fn lock_fd(&self) -> i32 {
        self.lock.as_raw_fd()
    }
}
fn scope(epoch: &str, boot_id: &str) -> Result<()> {
    if epoch.len() != 24
        || !epoch
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || boot_id.len() != 36
        || !boot_id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
    {
        return Err("Invalid recovery scope".into());
    }
    Ok(())
}
fn storage(runtime: &Path) -> Result<PathBuf> {
    let info = fs::symlink_metadata(runtime).map_err(|error| error.to_string())?;
    // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
    if !info.is_dir() || info.uid() != unsafe { libc::getuid() } || info.mode() & 0o077 != 0 {
        return Err("Recovery runtime must be private and owned".into());
    }
    let directory = runtime.join("lumen-application-observations");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .or_else(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                Ok(())
            } else {
                Err(error)
            }
        })
        .map_err(|error| error.to_string())?;
    let observed = fs::symlink_metadata(&directory).map_err(|error| error.to_string())?;
    if !observed.is_dir()
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        || observed.uid() != unsafe { libc::getuid() }
        || observed.mode() & 0o077 != 0
    {
        return Err("Recovery directory must be private and owned".into());
    }
    Ok(directory)
}
fn lease(directory: &Path, epoch: &str) -> Result<RecoveryLease> {
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory.join(format!("{epoch}.lock")))
        .map_err(|error| error.to_string())?;
    let info = lock.metadata().map_err(|error| error.to_string())?;
    if !info.is_file()
        // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
        || info.uid() != unsafe { libc::getuid() }
        || info.mode() & 0o077 != 0
        || info.nlink() != 1
    {
        return Err("Invalid recovery lease".into());
    }
    if lock.try_lock().is_err() {
        return Err("Recovery lease is already held".into());
    }
    let lock = RecoveryLease {
        file: lock,
        owner_pid: std::process::id() as libc::pid_t,
    };
    Ok(lock)
}
