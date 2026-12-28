//! Prove Scenefx software shaders, framebuffers, and changed compositor pixels.
use image::RgbImage;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Environment = HashMap<OsString, OsString>;
struct Args {
    sway: PathBuf,
    output: PathBuf,
    require_no_drm: bool,
}
fn args() -> Result<Args> {
    let mut sway = None;
    let mut output = None;
    let mut require_no_drm = false;
    let mut values = env::args_os().skip(1);
    while let Some(option) = values.next() {
        match option.to_str() {
            Some("--sway") => {
                sway = Some(PathBuf::from(values.next().ok_or("--sway needs a value")?))
            }
            Some("--output") => {
                output = Some(PathBuf::from(
                    values.next().ok_or("--output needs a value")?,
                ))
            }
            Some("--require-no-drm") => require_no_drm = true,
            _ => return Err(format!("Unknown option: {}", option.to_string_lossy()).into()),
        }
    }
    Ok(Args {
        sway: sway.ok_or("--sway is required")?,
        output: output.ok_or("--output is required")?,
        require_no_drm,
    })
}
fn no_render_devices() -> Result<bool> {
    let directory = Path::new("/dev/dri");
    if !directory.exists() {
        return Ok(true);
    }
    Ok(!fs::read_dir(directory)?.any(|entry| {
        entry
            .ok()
            .is_some_and(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
    }))
}
fn private_environment(private: &Path) -> Environment {
    let mut env: Environment = env::vars_os().collect();
    for key in [
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        env.remove(OsStr::new(key));
    }
    for (key, value) in [
        ("HOME", private.to_path_buf()),
        ("XDG_RUNTIME_DIR", private.to_path_buf()),
    ] {
        env.insert(key.into(), value.into_os_string());
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "gles2"),
        ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
    ] {
        env.insert(key.into(), value.into());
    }
    env
}
struct Processes(Vec<Child>);
impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                // Each fixture child starts a new process group; descendants must stop too.
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGTERM);
                }
                let deadline = Instant::now() + Duration::from_secs(5);
                while child.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(40));
                }
                if child.try_wait().ok().flatten().is_none() {
                    unsafe {
                        libc::killpg(child.id() as i32, libc::SIGKILL);
                    }
                }
                let _ = child.wait();
            }
        }
    }
}
use desktop::{call, ipc, launch, socket, wait, window};
fn run() -> Result<()> {
    let args = args()?;
    session::preflight(&args)?;
    let private = tempfile::Builder::new()
        .prefix("lumen-fx-software-")
        .tempdir()?;
    let mut env = private_environment(private.path());
    env.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", private.path().display()).into(),
    );
    let mut processes = Processes(Vec::new());
    session::bus(&args, &private, &mut env, &mut processes)?;
    let (conf, initial) = session::compositor(&args, &private, &mut env, &mut processes)?;
    let swaymsg = session::open_window(&args, &env, &mut processes)?;
    let (x, y, height) = pixels::bounds(&env, &swaymsg)?;
    pixels::capture(&args, &env, &conf, initial, &swaymsg)?;
    pixels::compare(&args, x, y, height)?;
    pixels::verify_renderer(&args)
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Software FX fixture failed: {error}");
        std::process::exit(1);
    }
}
mod desktop;
mod pixels;
mod session;
