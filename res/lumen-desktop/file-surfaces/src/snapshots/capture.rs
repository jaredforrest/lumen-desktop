use super::{
    MAX_SOURCE, MAX_WORKING_SET, Metadata, MetadataExt, OpenOptions, OpenOptionsExt,
    Path, PathBuf, PermissionsExt, Read, Snapshots, Write, failure, fs, private_directory,
};
use std::fs::File;
impl<I, V> Snapshots<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    fn open_source(
        &self,
        path: &Path,
        key: &str,
    ) -> Result<(File, File, Metadata), crate::captured::Unavailable> {
        let changed = || failure("source_changed", "The selected preview changed");
        let path_handle = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
            .open(path)
            .map_err(|_| changed())?;
        let info = path_handle.metadata().map_err(|_| changed())?;
        if !info.is_file() {
            return Err(failure(
                "unsupported",
                "This resource has no supported preview",
            ));
        }
        if info.len() > MAX_SOURCE {
            return Err(failure(
                "policy_limit",
                "This preview supports files up to 64 MiB",
            ));
        }
        if (self.identity)(path, &info).map_err(|_| changed())? != key {
            return Err(changed());
        }
        use std::os::fd::AsRawFd;
        let reopened = PathBuf::from(format!("/proc/self/fd/{}", path_handle.as_raw_fd()));
        let source = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(reopened)
            .map_err(|_| changed())?;
        if (self.identity)(path, &source.metadata().map_err(|_| changed())?)
            .map_err(|_| changed())?
            != key
        {
            return Err(changed());
        }
        Ok((path_handle, source, info))
    }
    fn temporary_copy(
        path: &Path,
        dir: &Path,
    ) -> Result<tempfile::NamedTempFile, crate::captured::Unavailable> {
        let changed = || failure("source_changed", "The selected preview changed");
        let suffix = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| format!(".{value}"))
            .unwrap_or_default();
        let temporary = tempfile::Builder::new()
            .suffix(&suffix)
            .tempfile_in(dir)
            .map_err(|_| failure("provider_failure", "Private preview storage is unavailable"))?;
        if temporary
            .as_file()
            .metadata()
            .map_err(|_| changed())?
            .mode()
            & 0o077
            != 0
        {
            return Err(failure(
                "provider_failure",
                "Private preview storage is unavailable",
            ));
        }
        Ok(temporary)
    }
    fn validate_copy(
        &self,
        path: &Path,
        key: &str,
        source: &File,
        size: u64,
        expected: u64,
    ) -> Result<(), crate::captured::Unavailable> {
        let changed = || failure("source_changed", "The selected preview changed");
        if size > MAX_SOURCE
            || size != expected
            || (self.identity)(path, &source.metadata().map_err(|_| changed())?)
                .map_err(|_| changed())?
                != key
        {
            return Err(changed());
        }
        (self.validate)(path, key).map_err(|_| changed())?;
        Ok(())
    }
    fn directory<'a>(&self, state: &'a mut super::State) -> Result<&'a Path, crate::captured::Unavailable> {
        let directory = match &mut state.directory {
            Some(directory) => directory,
            slot @ None => slot.insert(private_directory(self.runtime.as_deref())?),
        };
        Ok(directory.path())
    }

    pub fn capture(
        &self,
        path: &Path,
        key: &str,
        lease: Option<&str>,
    ) -> Result<PathBuf, crate::captured::Unavailable> {
        let lease = lease.unwrap_or(&self.provider_lease);
        let mut state = self.lock_state()?;
        Self::live(&mut state, lease)?;
        if let Some(copy) = state.copies.get(key).cloned() {
            Self::attach(&mut state, lease, key)?;
            return Ok(copy);
        }
        let changed = || failure("source_changed", "The selected preview changed");
        let (_path_handle, mut source, info) = self.open_source(path, key)?;
        if state.total.saturating_add(info.len()) > MAX_WORKING_SET {
            return Err(failure(
                "policy_limit",
                "The private preview working set is full",
            ));
        }
        let dir = self.directory(&mut state)?;
        let mut temporary = Self::temporary_copy(path, dir)?;
        let size = std::io::copy(
            &mut std::io::Read::by_ref(&mut source).take(MAX_SOURCE + 1),
            &mut temporary,
        )
        .map_err(|_| changed())?;
        self.validate_copy(path, key, &source, size, info.len())?;
        temporary.flush().map_err(|_| changed())?;
        fs::set_permissions(temporary.path(), fs::Permissions::from_mode(0o400))
            .map_err(|_| changed())?;
        let copy = temporary.into_temp_path().keep().map_err(|_| changed())?;
        state.total += size;
        state.sizes.insert(key.to_owned(), size);
        state.copies.insert(key.to_owned(), copy.clone());
        Self::attach(&mut state, lease, key)?;
        Ok(copy)
    }
}
