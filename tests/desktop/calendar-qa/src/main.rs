//! Run the calendar card and window fixtures in private D-Bus and headless Sway.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufRead};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
enum Mode {
    Card,
    Window,
    Popover,
    Toggle,
}

struct Args {
    mode: Mode,
    assets: PathBuf,
    output: PathBuf,
    launcher: PathBuf,
    font_config: Option<PathBuf>,
    inside: bool,
}

mod card;
mod compositor;
mod environment;
mod fixture;
mod launch;
mod popover;
mod session;
mod toggle;
mod window;
use card::card;
use compositor::{appearance, check_log, setup};
use fixture::backend;
use launch::outside;
use popover::popover;
use toggle::toggle;
use window::window;
fn mode_for(arg: &OsStr) -> Result<Mode> {
    match arg.to_str() {
        Some("card") => Ok(Mode::Card),
        Some("window") => Ok(Mode::Window),
        Some("popover") => Ok(Mode::Popover),
        Some("toggle") => Ok(Mode::Toggle),
        _ => return Err(format!("unknown argument: {}", arg.to_string_lossy()).into()),
    }
}

fn parse_args() -> Result<Args> {
    let mut input = env::args_os().skip(1);
    let mut mode = None;
    let mut assets = None;
    let mut output = None;
    let mut launcher = None;
    let mut font_config = None;
    let mut inside = false;
    while let Some(arg) = input.next() {
        match arg.to_str() {
            Some("--assets") => {
                assets = Some(PathBuf::from(input.next().ok_or("--assets needs a path")?))
            }
            Some("--output") => {
                output = Some(PathBuf::from(input.next().ok_or("--output needs a path")?))
            }
            Some("--launcher") => {
                launcher = Some(PathBuf::from(
                    input.next().ok_or("--launcher needs a path")?,
                ))
            }
            Some("--font-config") => {
                font_config = Some(PathBuf::from(
                    input.next().ok_or("--font-config needs a path")?,
                ));
            }
            Some("--inside") => inside = true,
            _ => mode = Some(mode_for(&arg)?),
        }
    }
    Ok(Args {
        mode: mode.ok_or(
            "usage: calendar-qa card|window|popover|toggle --assets PATH --output NEW-DIRECTORY [--launcher PATH] \
                [--font-config PATH]",
        )?,
        assets: assets.ok_or("--assets is required")?,
        output: output.ok_or("--output is required")?,
        launcher: launcher.unwrap_or_else(|| "lumen-desktop-shell".into()),
        font_config,
        inside,
    })
}

struct Session {
    mode: Mode,
    output: PathBuf,
    runtime: PathBuf,
    ui: PathBuf,
    env: Vec<(OsString, OsString)>,
    children: Vec<Child>,
}

fn expect(ok: bool, detail: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(detail.into()) }
}

fn main() -> Result<()> {
    if env::args_os()
        .next()
        .as_deref()
        .map(Path::new)
        .and_then(|path| path.file_name())
        == Some(OsStr::new("lumen-calendar"))
    {
        return backend();
    }
    let args = parse_args()?;
    if !args.inside {
        outside(&args)
    } else {
        match args.mode {
            Mode::Card => card(&args),
            Mode::Window => window(&args),
            Mode::Popover => popover(&args),
            Mode::Toggle => toggle(&args),
        }
    }
}

#[path = "../../fixture-support/checked_group.rs"]
mod checked_group;
