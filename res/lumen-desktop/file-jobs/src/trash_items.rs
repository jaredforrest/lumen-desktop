use super::{
    JobResult, MetadataExt, Path, PathBuf, Value, env, fs, json,
    local_path, now,
};
pub(super) fn quote_path(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

pub(super) fn unquote_path(value: &str) -> JobResult<String> {
    let bytes = value.as_bytes();
    let mut result = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        if bytes[offset] == b'%' {
            let text = std::str::from_utf8(
                bytes
                    .get(offset + 1..offset + 3)
                    .ok_or("Invalid Trash path")?,
            )
            .map_err(|_| "Invalid Trash path")?;
            result.push(u8::from_str_radix(text, 16).map_err(|_| "Invalid Trash path")?);
            offset += 3;
        } else {
            result.push(bytes[offset]);
            offset += 1;
        }
    }
    String::from_utf8(result).map_err(|_| "Invalid Trash path".into())
}

pub(super) fn trash_root() -> JobResult<PathBuf> {
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    Ok(data.join("Trash"))
}

fn mount_root(mut path: PathBuf) -> JobResult<PathBuf> {
    loop {
        let Some(parent) = path.parent().map(Path::to_path_buf) else {
            return Ok(path);
        };
        if parent == path
            || fs::metadata(&path)
                .map_err(|error| error.to_string())?
                .dev()
                != fs::metadata(&parent)
                    .map_err(|error| error.to_string())?
                    .dev()
        {
            return Ok(path);
        }
        path = parent;
    }
}

pub fn trash_items() -> JobResult<Vec<Value>> {
    let root = trash_root()?;
    let mut rows = Vec::new();
    let info_dir = root.join("info");
    let entries = match fs::read_dir(&info_dir) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(rows),
        Err(error) => return Err(error.to_string()),
    };
    let mut files = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|part| part == "trashinfo"))
        .collect::<Vec<_>>();
    files.sort();
    for info in files {
        if let Ok(row) = trash_item(&root, &info) {
            rows.push(row);
        }
    }
    Ok(rows)
}
fn parse_info(info: &Path) -> JobResult<(String, String)> {
    let raw = fs::read_to_string(&info).map_err(|error| error.to_string())?;
    let mut section = false;
    let mut original = None;
    let mut deleted = String::new();
    for line in raw.lines() {
        if line.starts_with('[') {
            section = line.trim() == "[Trash Info]";
            continue;
        }
        if !section {
            continue;
        }
        if let Some(path) = line.strip_prefix("Path=") {
            original = Some(unquote_path(path)?);
        }
        if let Some(date) = line.strip_prefix("DeletionDate=") {
            deleted = date.to_owned();
        }
    }
    Ok((original.ok_or("Missing Trash path")?, deleted))
}
fn trash_item(root: &Path, info: &Path) -> JobResult<Value> {
    let (mut original, deleted) = parse_info(info)?;
    if !original.starts_with('/') {
        original = mount_root(fs::canonicalize(&root).map_err(|error| error.to_string())?)?
            .join(original)
            .to_string_lossy()
            .to_string();
    }
    let original = local_path(&original)?;
    let name = info
        .file_name()
        .and_then(|part| part.to_str())
        .ok_or("Invalid Trash record")?
        .strip_suffix(".trashinfo")
        .ok_or("Invalid Trash record")?;
    let stored = root.join("files").join(name);
    let meta = fs::symlink_metadata(&stored).map_err(|error| error.to_string())?;
    let directory = if meta.file_type().is_symlink() {
        fs::metadata(&stored).is_ok_and(|info| info.is_dir())
    } else {
        meta.is_dir()
    };
    Ok(
        json!({"identity":{"device":meta.dev().to_string(),"inode":meta.ino().to_string()},
                "renameFollow":!meta.is_dir() && meta.nlink() == 1,
                "name":original.file_name().unwrap_or_default().to_string_lossy(),
                "path":stored,"uri":format!("file://{}", quote_path(&stored.to_string_lossy())),
                "original":original,"trashInfo":info,"directory":directory,
                "link":meta.file_type().is_symlink(),"size":meta.len(),
                "mtime":meta.mtime() as f64 + meta.mtime_nsec() as f64 / 1e9,
                "kind":"Trashed item","deleted":deleted}),
    )
}
pub(super) fn restore_info(path: &Path) -> JobResult<Option<Value>> {
    Ok(trash_items()?
        .into_iter()
        .find(|row| row["path"].as_str() == path.to_str()))
}

pub(super) fn unix_date() -> JobResult<String> {
    let time = now()? as libc::time_t;
    // SAFETY: Linux tm stores integers and a nullable timezone pointer, all zeroable.
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: time and local are distinct aligned input and output objects.
    if unsafe { libc::localtime_r(&time, &mut local) }.is_null() {
        return Err("Cannot read local time".into());
    }
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        local.tm_year + 1900,
        local.tm_mon + 1,
        local.tm_mday,
        local.tm_hour,
        local.tm_min,
        local.tm_sec
    ))
}
