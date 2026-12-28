//! Run a standalone QML fixture with a private home and software display.
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;
use std::{fs, io, os::unix::fs::PermissionsExt};

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

pub fn run(command: &mut Command, root: &Path, polls: u32) -> io::Result<Output> {
    let runtime = root.join("runtime");
    fs::create_dir(&runtime)?;
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
    let home = root.join("home");
    fs::create_dir(&home)?;
    let mut child = command
        .process_group(0)
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QPA_PLATFORMTHEME", "")
        .env("QT_QUICK_BACKEND", "software")
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("QT_ACCESSIBILITY", "0")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("NO_AT_BRIDGE", "1")
        .env("GTK_A11Y", "none")
        .env_remove("AT_SPI_BUS_ADDRESS")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    for _ in 0..polls {
        if child.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    unsafe {
        kill(-(child.id() as i32), 9);
    }
    child.wait_with_output()
}
