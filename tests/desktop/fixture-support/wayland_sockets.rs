//! Discover private Sway and Wayland sockets in the fixture runtime.
use super::*;

fn discover(folder: &Path, matches: impl Fn(&str) -> bool) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .is_some_and(|name| matches(&name.to_string_lossy()))
        }))
}

pub(super) fn first_match(folder: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    discover(folder, |name| name.starts_with(prefix))
}

pub(super) fn first_wayland(folder: &Path) -> Result<Option<PathBuf>> {
    discover(folder, |name| {
        name.starts_with("wayland-") && !name.ends_with(".lock")
    })
}
