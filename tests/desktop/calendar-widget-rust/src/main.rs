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
fn provider() -> Result<()> {
    let root = PathBuf::from(env::var("LUMEN_CALENDAR_FIXTURE")?);
    let real = PathBuf::from(env::var("LUMEN_CALENDAR_REAL")?);
    let mut line = String::new();
    BufReader::new(std::io::stdin()).read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    require(
        request["action"] == "list" || request["action"] == "load",
        "Read-only widget must not mutate or sync",
    )?;
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("requests.jsonl"))?;
    writeln!(log, "{}", serde_json::to_string(&request)?)?;
    if root.join("delay").exists() {
        pause(1500);
    }
    if root.join("unavailable").exists() {
        println!(
            "{}",
            json!({"error":"Synthetic calendar provider unavailable"})
        );
        return Ok(());
    }
    forward(&root, &real, request)
}
fn run() -> Result<()> {
    if env::args_os()
        .next()
        .and_then(|path| PathBuf::from(path).file_name().map(|v| v.to_os_string()))
        .as_deref()
        == Some(std::ffi::OsStr::new("lumen-calendar"))
    {
        return provider();
    }
    let opt = options()?;
    if !opt.inside {
        return private_session();
    }
    setup(opt)?.check()
}
fn main() {
    if let Err(error) = run() {
        eprintln!("calendar-widget fixture: {error}");
        std::process::exit(1);
    }
}
mod arguments;
mod days;
#[path = "../../fixture-support/widgets/driver.rs"]
mod driver;
mod events;
mod rollover;
mod session;
mod setup;
mod startup;
#[path = "../../fixture-support/widgets/support.rs"]
mod support;

fn forward(root: &std::path::Path, real: &std::path::Path, request: Value) -> Result<()> {
    let mut forwarded = request;
    forwarded["action"] = json!("list");
    let mut child = Command::new(real)
        .env("XDG_DATA_HOME", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    {
        let input = child.stdin.as_mut().ok_or("Calendar stdin missing")?;
        writeln!(input, "{}", serde_json::to_string(&forwarded)?)?;
    }
    let output = child.wait_with_output()?;
    require(
        output.status.success(),
        format!(
            "Rust calendar failed: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    std::io::stdout().write_all(&output.stdout)?;
    Ok(())
}
