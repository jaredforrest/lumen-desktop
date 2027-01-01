use super::{
    Digest, DirBuilderExt, File, MetadataExt, OpenOptions, OpenOptionsExt, Path, PathBuf,
    PermissionsExt, Read, Sha256, Value, Write, fs, validate,
};
fn owned(metadata: &fs::Metadata, directory: bool) -> Result<(), String> {
    // SAFETY: getuid takes no arguments and returns the real UID for the layout state check.
    if metadata.uid() != unsafe { libc::getuid() }
        || metadata.permissions().mode() & 0o077 != 0
        || (if directory {
            !metadata.is_dir()
        } else {
            !metadata.is_file()
        })
    {
        return Err("Desktop arrangement requires owned private storage".into());
    }
    Ok(())
}

fn state_root() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("lumen-desktop/desktop-layouts")
}

pub(super) fn lock_directory(directory: &str) -> Result<(PathBuf, PathBuf, File), String> {
    let folder = fs::metadata(directory).map_err(|error| error.to_string())?;
    if !folder.is_dir() {
        return Err("Desktop location is not a directory".into());
    }
    let key = format!(
        "{:x}",
        Sha256::digest(format!("{}:{}", folder.dev(), folder.ino()).as_bytes())
    );
    let root = state_root();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&root)
        .map_err(|error| error.to_string())?;
    let root_info = fs::symlink_metadata(&root).map_err(|error| error.to_string())?;
    owned(&root_info, true)?;
    let lock_path = root.join(format!("{key}.lock"));
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(lock_path)
        .map_err(|error| error.to_string())?;
    owned(&lock.metadata().map_err(|error| error.to_string())?, false)?;
    if let Err(error) = lock.lock() {
        return Err(error.to_string());
    }
    let path = root.join(format!("{key}.json"));
    Ok((root, path, lock))
}
pub(super) fn load(path: &Path, layout: Value) -> Result<Value, String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path);
    let file = match file {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(layout),
        Err(_) => return Err("Desktop arrangement could not be read safely".into()),
    };
    let info = file.metadata().map_err(|error| error.to_string())?;
    owned(&info, false)?;
    if info.len() > 2_000_000 {
        return Err("Desktop arrangement exceeds its size limit".into());
    }
    let mut bytes = Vec::new();
    file.take(2_000_001)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    validate(&serde_json::from_slice::<Value>(&bytes).map_err(|error| error.to_string())?)
}
pub(super) fn persist(root: &Path, path: &Path, layout: &Value) -> Result<(), String> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let temporary = root.join(format!(".layout-{}-{nonce}", std::process::id()));
    let write_result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer(&mut file, layout).map_err(|error| error.to_string())?;
        file.flush().map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        fs::rename(&temporary, path).map_err(|error| error.to_string())?;
        File::open(root)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| error.to_string())?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    write_result
}
