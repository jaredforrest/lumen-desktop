use super::{
    DirBuilderExt, LIMIT, MAX_QUERY, MetadataExt, OpenOptionsExt, Path, PathBuf, Read,
    Result, SystemTime, UNIX_EPOCH, Value, Write, env, fs, json,
};
fn state_root() -> Result<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    Ok(base.join("lumen-desktop/search"))
}

fn private(path: &Path, directory: bool) -> Result<()> {
    let info = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let valid = if directory {
        info.is_dir()
    } else {
        info.is_file()
    };
    // SAFETY: getuid takes no arguments and returns the real UID for the search history check.
    if info.uid() != unsafe { libc::getuid() } || !valid || info.mode() & 0o077 != 0 {
        return Err(format!(
            "Search history requires an owned private {}",
            if directory { "directory" } else { "file" }
        ));
    }
    Ok(())
}

pub(super) fn generation() -> Result<String> {
    let mut bytes = [0u8; 32];
    fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|value| format!("{value:02x}")).collect())
}

pub(super) fn write(path: &Path, value: &Value) -> Result<()> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = path.with_file_name(format!(".queries-{}-{unique}", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(value.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temporary, path).map_err(|e| e.to_string())
    })();
    let _ = fs::remove_file(&temporary);
    result
}

pub(super) fn read(path: &Path) -> Result<Vec<String>> {
    if !path.exists() && fs::symlink_metadata(path).is_err() {
        return Ok(Vec::new());
    }
    private(path, false)?;
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 65536 {
        return Err("Search history exceeds its size limit".into());
    }
    let value: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let rows = value
        .as_array()
        .ok_or("Search history is malformed; clear it to reset")?;
    if rows.len() > LIMIT {
        return Err("Search history is malformed; clear it to reset".into());
    }
    let mut result = Vec::new();
    for row in rows {
        let query = row
            .as_str()
            .ok_or("Search history is malformed; clear it to reset")?;
        if query.is_empty() || query.chars().count() > MAX_QUERY || query.chars().any(|c| c < ' ') {
            return Err("Search history is malformed; clear it to reset".into());
        }
        result.push(query.to_owned());
    }
    Ok(result)
}

pub(super) fn lock_history() -> Result<(PathBuf, fs::File)> {
    let root = state_root()?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&root)
        .map_err(|e| e.to_string())?;
    private(&root, true)?;
    let lock_path = root.join("history.lock");
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&lock_path)
        .map_err(|e| e.to_string())?;
    private(&lock_path, false)?;
    if lock.lock().is_err() {
        return Err("Search history lock failed".into());
    }
    Ok((root, lock))
}
pub(super) fn current_generation(epoch: &Path) -> Result<String> {
    let current = if epoch.exists() || fs::symlink_metadata(epoch).is_ok() {
        private(epoch, false)?;
        if fs::metadata(epoch).map_err(|e| e.to_string())?.len() > 128 {
            return Err("Invalid history generation".into());
        }
        let value: Value = serde_json::from_slice(&fs::read(epoch).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let token = value.as_str().ok_or("Invalid history generation")?;
        if token.len() != 64
            || !token
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            return Err("Invalid history generation".into());
        }
        token.to_owned()
    } else {
        let token = generation()?;
        write(epoch, &json!(token))?;
        token
    };
    Ok(current)
}
