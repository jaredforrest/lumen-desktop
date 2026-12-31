use super::{JobResult, Path, PathBuf, fs};
pub(super) fn destination_for(
    source: &Path,
    destination: &Path,
    moving: bool,
    conflict: &str,
) -> JobResult<(PathBuf, PathBuf)> {
    let src = fs::canonicalize(source).map_err(|error| error.to_string())?;
    let parent = fs::canonicalize(destination.parent().ok_or("Invalid destination")?)
        .map_err(|error| error.to_string())?;
    let mut dst = parent.join(destination.file_name().ok_or("Invalid destination")?);
    if dst == src && (moving || conflict != "keep-both") {
        return Err("Choose a different destination".into());
    }
    if source.is_dir() && !source.is_symlink() && parent.starts_with(&src) {
        return Err("A folder cannot be placed inside itself".into());
    }
    if fs::symlink_metadata(&dst).is_ok() {
        if conflict != "keep-both" {
            return Err("Skipped: an item with this name already exists".into());
        }
        dst = available_name(&dst)?;
    }
    Ok((parent, dst))
}
fn available_name(original: &Path) -> JobResult<PathBuf> {
    let mut dst = original.to_owned();
    let stem = original
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or("Invalid name")?;
    let suffix = original
        .extension()
        .and_then(|name| name.to_str())
        .map(|s| format!(".{s}"))
        .unwrap_or_default();
    for index in 2..10002 {
        dst = original.with_file_name(format!("{stem} copy {index}{suffix}"));
        if fs::symlink_metadata(&dst).is_err() {
            break;
        }
    }
    if fs::symlink_metadata(&dst).is_ok() {
        return Err("No available copy name".into());
    }
    Ok(dst)
}
