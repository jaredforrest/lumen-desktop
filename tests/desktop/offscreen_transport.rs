//! Transport tests create their private roots before starting the QML client.
#[path = "offscreen_defaults.rs"]
mod defaults;
use std::{path::Path, process::Command};

pub(super) fn quickshell(root: &Path) -> Command {
    let mut command = Command::new("quickshell");
    defaults::configure(&mut command, root);
    command
        .envs([
            ("QT_ACCESSIBILITY", "0"),
            ("NO_AT_BRIDGE", "1"),
            ("GTK_A11Y", "none"),
        ])
        .env_remove("DISPLAY")
        .env_remove("AT_SPI_BUS_ADDRESS");
    command
}
