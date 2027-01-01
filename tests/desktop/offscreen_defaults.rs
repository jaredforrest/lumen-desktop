//! Shared process settings for prepared private offscreen roots.
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub(super) fn configure(command: &mut Command, root: &Path) {
    command
        .process_group(0)
        .envs([
            ("HOME", root.join("home")),
            ("XDG_RUNTIME_DIR", root.join("runtime")),
            ("XDG_DATA_HOME", root.join("data")),
            ("XDG_CONFIG_HOME", root.join("config")),
            ("XDG_CACHE_HOME", root.join("cache")),
        ])
        .envs([
            ("QT_QPA_PLATFORM", "offscreen"),
            ("QT_QPA_PLATFORMTHEME", ""),
            ("QT_QUICK_BACKEND", "software"),
        ])
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
}
