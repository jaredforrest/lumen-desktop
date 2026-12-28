use super::*;
pub(super) fn immutable_input(path: &Path, directory: bool) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    ensure(
        path.starts_with("/nix/store")
            && if directory {
                path.is_dir()
            } else {
                path.is_file()
            },
        "Exact installed immutable input with the required file type is required",
    )?;
    Ok(path)
}
pub(super) fn executable(path: &Path) -> Result<PathBuf> {
    let path = immutable_input(path, false)?;
    ensure(
        fs::metadata(&path)?.permissions().mode() & 0o111 != 0,
        "Installed executable permission required",
    )?;
    Ok(path)
}
