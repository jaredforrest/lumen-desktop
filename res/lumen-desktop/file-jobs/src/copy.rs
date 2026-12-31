use super::{
    BTreeMap, File, JobResult, Jobs, MetadataExt, OpenOptions, OpenOptionsExt, Path,
    PathBuf, PermissionsExt, Read, Write, copy_tag_metadata, fs, metadata_signature,
    preserve_times, symlink,
};
impl Jobs {
    pub(super) fn copy(
        &self,
        id: &str,
        source: &Path,
        destination: &Path,
        observed: &BTreeMap<PathBuf, fs::Metadata>,
    ) -> JobResult<()> {
        self.check(id)?;
        let info = fs::symlink_metadata(source).map_err(|error| error.to_string())?;
        let original = observed.get(source).ok_or("Source changed while copying")?;
        if metadata_signature(&info) != metadata_signature(original) {
            return Err("Source changed while copying".into());
        }
        if info.is_dir() {
            self.copy_directory(id, source, destination, observed, &info, original)?;
        } else if info.file_type().is_symlink() {
            symlink(
                fs::read_link(source).map_err(|error| error.to_string())?,
                destination,
            )
            .map_err(|error| error.to_string())?;
        } else if info.is_file() {
            self.copy_file(id, source, destination, &info, original)?;
        } else {
            return Err("Device files, sockets and pipes cannot be copied".into());
        }
        Ok(())
    }

    fn copy_directory(
        &self,
        id: &str,
        source: &Path,
        destination: &Path,
        observed: &BTreeMap<PathBuf, fs::Metadata>,
        info: &fs::Metadata,
        original: &fs::Metadata,
    ) -> JobResult<()> {
        fs::create_dir(destination).map_err(|error| error.to_string())?;
        fs::set_permissions(destination, fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
        for child in fs::read_dir(source).map_err(|error| error.to_string())? {
            let child = child.map_err(|error| error.to_string())?;
            self.copy(
                id,
                &child.path(),
                &destination.join(child.file_name()),
                observed,
            )
            .map_err(|error| format!("{}: {error}", child.path().display()))?;
        }
        copy_tag_metadata(source, destination).map_err(|error| format!("tags: {error}"))?;
        fs::set_permissions(
            destination,
            fs::Permissions::from_mode(info.mode() & 0o7777),
        )
        .map_err(|error| format!("mode: {error}"))?;
        preserve_times(destination, original).map_err(|error| format!("times: {error}"))?;
        Ok(())
    }
    fn copy_file(
        &self,
        id: &str,
        source: &Path,
        destination: &Path,
        info: &fs::Metadata,
        original: &fs::Metadata,
    ) -> JobResult<()> {
        let mut input = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(source)
            .map_err(|error| error.to_string())?;
        let opened = input.metadata().map_err(|error| error.to_string())?;
        if !opened.is_file() || opened.dev() != info.dev() || opened.ino() != info.ino() {
            return Err("Source changed while copying".into());
        }
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(destination)
            .map_err(|error| error.to_string())?;
        self.copy_bytes(id, &mut input, &mut output)?;
        copy_tag_metadata(source, destination).map_err(|error| format!("tags: {error}"))?;
        fs::set_permissions(
            destination,
            fs::Permissions::from_mode(info.mode() & 0o7777),
        )
        .map_err(|error| format!("mode: {error}"))?;
        preserve_times(destination, original).map_err(|error| format!("times: {error}"))?;
        Ok(())
    }
    fn copy_bytes(&self, id: &str, input: &mut File, output: &mut File) -> JobResult<()> {
        let mut buffer = vec![0; 1024 * 1024];
        loop {
            self.check(id)?;
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
            self.add_bytes(id, count);
        }
        output.flush().map_err(|error| error.to_string())?;
        output.sync_all().map_err(|error| error.to_string())?;
        Ok(())
    }
}
