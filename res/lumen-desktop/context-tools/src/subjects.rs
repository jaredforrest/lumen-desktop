use super::{
    Command, Path, PathBuf, PermissionsExt, ToolResult, Value, absolute, fs, json, quoted, xdg,
};
pub(super) fn subjects() -> ToolResult<PathBuf> {
    let path = xdg("XDG_CACHE_HOME", ".cache")?.join("lumen-desktop/subjects");
    fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    Ok(path)
}

pub(super) fn subject_source(cache: &Path, value: &str) -> ToolResult<PathBuf> {
    let path = PathBuf::from(value);
    let metadata =
        fs::symlink_metadata(&path).map_err(|_| "The subject preview is no longer available")?;
    let name = path
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or("");
    let valid_name = name.strip_suffix(".png").is_some_and(|id| {
        id.len() == 32
            && id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    });
    let invalid = "The subject preview is no longer available";
    let parent = path.parent().ok_or(invalid)?.canonicalize().map_err(|_| invalid)?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || !valid_name
        || parent != cache.canonicalize().map_err(|_| invalid)?
    {
        return Err("The subject preview is no longer available".into());
    }
    Ok(path)
}

fn file_uri(path: &Path) -> ToolResult<String> {
    Ok(format!(
        "file://{}",
        quoted(path.to_str().ok_or("Invalid path")?, true)
    ))
}

pub(super) fn cutout(value: &str) -> ToolResult<Value> {
    let path = absolute(value)?;
    let suffix = path
        .extension()
        .and_then(|part| part.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let metadata = fs::metadata(&path).map_err(|error| error.to_string())?;
    if !["png", "jpg", "jpeg", "webp"].contains(&suffix.as_str())
        || !metadata.is_file()
        || metadata.len() > 32 * 1024 * 1024
    {
        return Err("Choose a PNG, JPEG or WebP image up to 32 MB".into());
    }
    let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|error| error.to_string())?
        .trim()
        .replace('-', "");
    let target = subjects()?.join(format!("{uuid}.png"));
    let result = Command::new("timeout")
        .args([
            "65s",
            "prlimit",
            "--as=4294967296",
            "--cpu=60",
            "--",
            "rembg",
            "i",
            "-m",
            "u2netp",
            path.to_str().ok_or("Invalid path")?,
            target.to_str().ok_or("Invalid path")?,
        ])
        .env("OMP_NUM_THREADS", "4")
        .output()
        .map_err(|error| error.to_string())?;
    if !result.status.success() {
        let _ = fs::remove_file(&target);
        return Err("Subject extraction failed".into());
    }
    let mut permissions = fs::metadata(&target)
        .map_err(|error| error.to_string())?
        .permissions();
    permissions.set_mode(0o600);
    fs::set_permissions(&target, permissions).map_err(|error| error.to_string())?;
    Ok(json!({"subject":target,"uri":file_uri(&target)?,
                "message":"Subject extracted locally · inspect the edges before saving"}))
}
