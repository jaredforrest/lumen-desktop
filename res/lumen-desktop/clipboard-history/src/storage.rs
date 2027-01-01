use super::{
    DirBuilderExt, File, MetadataExt, OpenOptions, OpenOptionsExt, Path, PermissionsExt, Read,
    Result, Value, Write, fs,
};
pub(super) fn private_directory(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| error.to_string())?;
    let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    // SAFETY: getuid takes no arguments and returns the real UID for the clipboard storage check.
    if !info.is_dir() || info.uid() != unsafe { libc::getuid() } {
        return Err("History directory is not a private owned directory".into());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn file(path: &Path, max: u64) -> Result<Option<File>> {
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path);
    let opened = match opened {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let info = opened.metadata().map_err(|error| error.to_string())?;
    if !info.is_file()
        // SAFETY: getuid takes no arguments and returns the real UID for the clipboard storage check.
        || info.uid() != unsafe { libc::getuid() }
        || info.mode() & 0o077 != 0
        || info.len() > max
    {
        return Err("Invalid private history storage".into());
    }
    Ok(Some(opened))
}

pub(super) fn read_json(path: &Path, max: u64) -> Result<Option<Value>> {
    let Some(file) = file(path, max)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > max {
        return Err("Invalid private history storage".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| error.to_string())
}

pub(super) fn random_id() -> Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|error| error.to_string())?
        .trim()
        .replace('-', ""))
}

pub(super) fn atomic(path: &Path, value: &Value) -> Result<()> {
    let temporary = path.parent().ok_or("Invalid history path")?.join(format!(
        ".pending-{}-{}",
        std::process::id(),
        random_id()?
    ));
    let result = (|| -> Result<()> {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut output, value).map_err(|error| error.to_string())?;
        output.flush().map_err(|error| error.to_string())?;
        output.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temporary, path).map_err(|error| error.to_string())?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    result
}
