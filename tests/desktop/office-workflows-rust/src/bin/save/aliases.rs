use super::*;
pub(super) fn create_alias(kind: &str, original: &Path, alias: &Path, target: &Path) -> Result<()> {
    match kind {
        "legacy-hardlink" => fs::hard_link(&original, &alias)?,
        "legacy-symlink" => std::os::unix::fs::symlink(&original, &alias)?,
        "destination-hardlink" => fs::hard_link(&original, &target)?,
        "destination-symlink" => std::os::unix::fs::symlink(&original, &target)?,
        _ => unreachable!(),
    }
    Ok(())
}
pub(super) fn verify_alias(
    kind: &str,
    original: &Path,
    alias: &Path,
    target: &Path,
    before: &str,
) -> Result<()> {
    if kind.starts_with("legacy") {
        ensure(
            formats::digest(&alias)? == before && alias.is_symlink() == (kind == "legacy-symlink"),
            "Legacy alias changed",
        )?;
        ensure(
            target.metadata()?.permissions().mode() & 0o777 == 0o600,
            "New target permissions not private",
        )?;
    }
    ensure(
        !target.is_symlink() && target.metadata()?.ino() != original.metadata()?.ino(),
        "Target retains alias",
    )?;
    Ok(())
}
