use super::{
    AsRawFd, File, MetadataExt, OpenOptions, OpenOptionsExt, OsStrExt, Path, PathBuf,
    Read, ToolResult, Value, Write, absolute, env, fs, json, subject_source,
};
pub(super) fn file_facts(metadata: &fs::Metadata) -> [i128; 6] {
    [
        metadata.dev() as i128,
        metadata.ino() as i128,
        metadata.mode() as i128,
        metadata.size() as i128,
        metadata.mtime() as i128 * 1_000_000_000 + metadata.mtime_nsec() as i128,
        metadata.ctime() as i128 * 1_000_000_000 + metadata.ctime_nsec() as i128,
    ]
}

fn captured_facts(value: &Value) -> ToolResult<Option<[i128; 6]>> {
    if value.is_null() {
        return Ok(None);
    }
    let values = value.as_array().ok_or("Invalid captured file version")?;
    if values.len() != 6 {
        return Err("Invalid captured file version".into());
    }
    let mut facts = [0_i128; 6];
    for (index, item) in values.iter().enumerate() {
        let wire = item.as_str().ok_or("Invalid captured file version")?;
        let number = wire
            .parse::<i128>()
            .map_err(|_| "Invalid captured file version")?;
        if number.to_string() != wire || number < i64::MIN as i128 || number > u64::MAX as i128 {
            return Err("Invalid captured file version".into());
        }
        facts[index] = number;
    }
    Ok(Some(facts))
}

pub(super) fn subject_bytes(cache: &Path, source: &str, expected: &Value) -> ToolResult<Vec<u8>> {
    let path = subject_source(cache, source)?;
    let before = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
    let facts = file_facts(&before);
    if !before.is_file()
        || before.len() > 64 * 1024 * 1024
        || captured_facts(expected)?.is_some_and(|value| value != facts)
    {
        return Err("The captured subject changed".into());
    }
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
        .map_err(|error| error.to_string())?;
    if file_facts(&file.metadata().map_err(|error| error.to_string())?) != facts {
        return Err("The captured subject changed".into());
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    Read::by_ref(&mut file)
        .take(before.len() + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 != before.len()
        || file_facts(
            &fs::metadata(format!("/proc/self/fd/{}", file.as_raw_fd()))
                .map_err(|error| error.to_string())?,
        ) != facts
    {
        return Err("The captured subject changed".into());
    }
    Ok(bytes)
}

pub(super) fn save_subject(
    cache: &Path,
    source: &str,
    destination: &str,
    overwrite: bool,
    expected: &Value,
) -> ToolResult<Value> {
    let path = if let Some(tail) = destination.strip_prefix("~/") {
        PathBuf::from(env::var_os("HOME").ok_or("HOME is missing")?).join(tail)
    } else {
        absolute(destination)?
    };
    if !path
        .extension()
        .is_some_and(|part| part.eq_ignore_ascii_case("png"))
    {
        return Err("Save the transparent image as PNG".into());
    }
    let bytes = subject_bytes(cache, source, expected)?;
    let name =
        fs::read_to_string("/proc/sys/kernel/random/uuid").map_err(|error| error.to_string())?;
    let staged = path
        .parent()
        .ok_or("Invalid destination")?
        .join(format!(".lumen-export-{}", name.trim()));
    let result = write_staged(&path, &staged, &bytes, overwrite);
    let _ = fs::remove_file(staged);
    result?;
    Ok(json!({"message":format!("Saved {}", path.display())}))
}
fn write_staged(path: &Path, staged: &Path, bytes: &[u8], overwrite: bool) -> ToolResult<()> {
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(staged)
        .map_err(|error| error.to_string())?;
    output.write_all(bytes).map_err(|error| error.to_string())?;
    output.sync_all().map_err(|error| error.to_string())?;
    let from =
        std::ffi::CString::new(staged.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    let to =
        std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    let flags = if overwrite { 0 } else { libc::RENAME_NOREPLACE };
    // SAFETY: both C paths outlive this synchronous rename and flags select the overwrite policy.
    let status = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            flags,
        )
    };
    if status != 0 {
        let error = std::io::Error::last_os_error();
        return Err(if error.kind() == std::io::ErrorKind::AlreadyExists {
            "Destination exists; confirm replacement before saving".into()
        } else {
            error.to_string()
        });
    }
    File::open(path.parent().ok_or("Invalid destination")?)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| error.to_string())?;
    Ok(())
}
