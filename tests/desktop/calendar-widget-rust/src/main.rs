//! Exercise the real calendar widget with a private calendar mirror and compositor.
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
#[path = "../../fixture-support/controls/asset_tree.rs"]
mod asset_tree;
#[path = "../../fixture-support/controls/helpers.rs"]
mod helpers;
#[path = "../../fixture-support/controls/runtime.rs"]
mod runtime;
use asset_tree::copy_tree;
use helpers::{fail, number, pause, read_json, require, save_json};
use runtime::{first_file, launcher_environment, resolve_command, wait};
use support::find_node;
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
use arguments::options;
use session::private_session;
struct Managed(Child);
use driver::Driver;
const WINDOW_TITLE: &str = "Calendar widget fixture";
const CONTROL_LABEL: &str = "Calendar widget";
use setup::setup;
impl Driver {
    fn focus_until(&self, name: &str) -> Result<()> {
        for _ in 0..12 {
            self.key(&["-k", "Tab"])?;
            if self.state()?["focus"] == name {
                return Ok(());
            }
        }
        Err(fail(format!(
            "Keyboard focus did not reach {name}: {}",
            self.state()?
        )))
    }

    fn start(&mut self) -> Result<()> {
        self.compositor()?;
        self.launch(Path::new("wtype"), &["-s", "120000"], "keyboard.log")?;
        self.pointer = Some(Managed::launch(
            &self.opt.pointer_tool,
            &["pointer", "move", "0", "0"],
            &self.vars,
            &self.out.join("pointer.log"),
            true,
        )?);
        self.command("m 0.5 0.5")?;
        let qml = self.qml.to_str().ok_or("Non-UTF8 QML path")?.to_owned();
        self.launch(Path::new("quickshell"), &["-p", &qml], "shell.log")?;
        self.wait_for("calendar widget window", || Ok(self.window().is_ok()))?;
        self.wait_for("calendar widget loaded", || {
            let state = self.state()?;
            Ok(state["ready"] == true && state["loaded"] == true)
        })
    }
    fn check(&mut self) -> Result<()> {
        self.start()?;
        let mut checks = Vec::new();
        self.wall_time(&mut checks)?;
        self.rollover()?;
        self.mixed(&mut checks)?;
        let before = self.body()?;
        self.select_day(&mut checks, before)?;
        self.open_event(&mut checks, before)?;
        self.focus_related()?;
        self.keyboard_related(before)?;
        self.pointer_related(&mut checks, before)?;
        self.grid(&mut checks, before)?;
        self.held_day(&mut checks)?;
        self.held_link(&mut checks)?;
        self.provider_failure(&mut checks)?;
        self.report(&mut checks)
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("calendar-widget fixture: {error}");
        std::process::exit(1);
    }
}
#[path = "../../fixture-support/widgets/calendar_provider.rs"]
mod provider;
use provider::run;
#[path = "../../fixture-support/widgets/calendar_arguments.rs"]
mod arguments;
mod days;
#[path = "../../fixture-support/controls/window.rs"]
mod driver;
mod events;
#[path = "../../fixture-support/controls/keyboard.rs"]
mod keyboard;
mod rollover;
mod session;
mod setup;
mod startup;
#[path = "../../fixture-support/controls/tree.rs"]
mod support;
