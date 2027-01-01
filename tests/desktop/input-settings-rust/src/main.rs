//! Exercise per-device preferences through genuine disposable virtual devices.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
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
    output: PathBuf,
    assets: Option<PathBuf>,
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
type Environment = BTreeMap<String, String>;
mod checks;
mod devices;
#[path = "../../fixture-support/controls/helpers.rs"]
mod helpers;
use helpers::{fail, number, pause, read_json, require, save_json};
#[path = "../../fixture-support/controls/runtime.rs"]
mod runtime;
use runtime::{first_file, launcher_environment, resolve_command, wait};
#[path = "../../fixture-support/controls/tree.rs"]
mod tree;
use tree::find_node;
#[path = "../../fixture-support/controls/window.rs"]
mod driver;
use driver::Driver;
const WINDOW_TITLE: &str = "Input fixture";
const CONTROL_LABEL: &str = "Input";
impl Driver {
    fn inputs(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_inputs"])?,
        )?)
    }
}

#[path = "../../fixture-support/settings/pixels.rs"]
mod pixels;
mod session;
mod setup;
mod startup;
use pixels::*;
use session::*;
use setup::setup;
include!("../../fixture-support/controls/settings_run.rs");
fn main() {
    if let Err(error) = run() {
        eprintln!("input-settings fixture: {error}");
        std::process::exit(1);
    }
}
