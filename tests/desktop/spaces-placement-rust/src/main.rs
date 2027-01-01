//! Native workspace and output placement, in a disposable compositor and bus.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
#[path = "../../fixture-support/new_session.rs"]
mod new_session;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn check(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn path(value: &Path) -> String {
    value.to_string_lossy().into_owned()
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn unique_dir() -> Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = PathBuf::from(format!(
        "/tmp/lsp-{}-{}",
        std::process::id(),
        stamp % 1_000_000_000
    ));
    fs::create_dir(&root)?;
    Ok(root)
}
struct Children(Vec<Child>);
use checks::inside;
use process::*;
use state::*;
type Environment = BTreeMap<String, String>;
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut output_dir = None;
    let mut launcher = None;
    let mut compositor = PathBuf::from("sway");
    let mut inside_flag = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--output") => {
                output_dir = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => compositor = PathBuf::from(args.next().ok_or("Missing compositor")?),
            Some("--inside") => inside_flag = true,
            _ => return Err(fail(format!("Unknown argument: {}", arg.to_string_lossy()))),
        }
    }
    let output_dir = absolute_output(output_dir)?;
    let launcher = launcher.ok_or("Missing --launcher")?.canonicalize()?;
    let compositor = compositor.canonicalize()?;
    if inside_flag {
        return inside(&output_dir, &launcher, &compositor);
    }
    outer(output_dir, launcher, compositor)
}
fn outer(output_dir: PathBuf, launcher: PathBuf, compositor: PathBuf) -> Result<()> {
    let private = unique_dir()?;
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    vars.insert("HOME".into(), path(&private));
    vars.insert("XDG_RUNTIME_DIR".into(), path(&private));
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/absent-system", private.display()),
    );
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        vars.insert(
            format!("XDG_{key}_HOME"),
            path(&private.join(key.to_lowercase())),
        );
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    let current = env::current_exe()?;
    let status = Command::new("dbus-run-session")
        .arg("--")
        .arg(current)
        .args([
            "--output",
            &path(&output_dir),
            "--launcher",
            &path(&launcher),
            "--sway",
            &path(&compositor),
            "--inside",
        ])
        .env_clear()
        .envs(&vars)
        .status();
    let cleanup = fs::remove_dir_all(&private);
    cleanup?;
    check(status?.success(), "Native spaces placement failed")
}
mod checks;
mod process;
mod state;
fn absolute_output(output_dir: Option<PathBuf>) -> Result<PathBuf> {
    let output_dir = output_dir.ok_or("Missing --output")?;
    let output_dir = if output_dir.is_absolute() {
        output_dir
    } else {
        env::current_dir()?.join(output_dir)
    };
    Ok(output_dir)
}
mod display;
