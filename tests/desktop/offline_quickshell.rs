//! Keep fixtures that need no system bus or audio away from live providers.
use std::{path::Path, process::Command};

pub fn command(root: &Path) -> Command {
    let mut command = Command::new("quickshell");
    command
        .arg("-p")
        .arg(root)
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system", root.display()),
        )
        .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
        .env("PIPEWIRE_REMOTE", "no-pipewire");
    command
}
