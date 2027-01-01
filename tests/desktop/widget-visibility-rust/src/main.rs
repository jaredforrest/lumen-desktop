//! Exercise desktop widget visibility, focus, and paint on two private outputs.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    pointer_tool: PathBuf,
    calendar_runtime: PathBuf,
    output: PathBuf,
    assets: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
struct Managed(Child);
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let end = Instant::now() + Duration::from_secs(4);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() > end {
                    unsafe {
                        libc::killpg(self.0.id() as i32, libc::SIGKILL);
                    }
                    let _ = self.0.wait();
                    break;
                }
                pause(30);
            }
        }
    }
}
struct Driver {
    opt: Options,
    vars: BTreeMap<String, String>,
    runtime: PathBuf,
    out: PathBuf,
    qml: PathBuf,
    processes: Vec<Managed>,
    pointer: Option<Managed>,
}
struct Image {
    width: usize,
    height: usize,
    channels: usize,
    bytes: Vec<u8>,
}
type Environment = BTreeMap<String, String>;
mod calendar;
mod capture;
mod checks;
#[path = "../../fixture-support/controls/helpers.rs"]
mod helpers;
use helpers::{fail, number, pause, read_json, require, save_json};
#[path = "../../fixture-support/controls/runtime.rs"]
mod runtime;
use runtime::{first_file, launcher_environment, resolve_command, wait};
mod driver;
mod focus;
mod pixels;
mod session;
mod setup;
mod startup;
mod visibility;
use pixels::*;
use session::*;
use setup::setup;
#[path = "../../fixture-support/widgets/calendar_provider.rs"]
mod provider;
use provider::run;
#[path = "../../fixture-support/widgets/calendar_arguments.rs"]
mod arguments;
use arguments::options;
#[path = "../../fixture-support/controls/asset_tree.rs"]
mod asset_tree;
use asset_tree::copy_tree;
mod widgets;
fn main() {
    if let Err(error) = run() {
        eprintln!("widget-visibility fixture: {error}");
        std::process::exit(1);
    }
}
