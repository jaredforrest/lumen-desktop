//! Shared process isolation for standalone offscreen fixtures.
#[path = "offscreen_defaults.rs"]
mod defaults;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::{fs, io};

pub fn configure(
    command: &mut Command,
    root: &Path,
    disable_accessibility: bool,
) -> io::Result<()> {
    let runtime = root.join("runtime");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let home = root.join("home");
    fs::create_dir(&home)?;
    defaults::configure(command, root);
    if disable_accessibility {
        command
            .env("QT_ACCESSIBILITY", "0")
            .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
            .env("NO_AT_BRIDGE", "1")
            .env("GTK_A11Y", "none")
            .env_remove("AT_SPI_BUS_ADDRESS");
    }
    Ok(())
}

pub fn poll_exit(child: &mut std::process::Child, polls: u32) -> io::Result<()> {
    for _ in 0..polls {
        if child.try_wait()?.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}
