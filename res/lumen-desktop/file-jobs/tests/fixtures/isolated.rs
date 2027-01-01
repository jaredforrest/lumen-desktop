use std::{path::Path, process::Command};

pub fn command(bin: &str, root: &Path) -> Command {
    let mut command = Command::new(bin);
    command
        .env("HOME", root.join("home"))
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"));
    command
}
