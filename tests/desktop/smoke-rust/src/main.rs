//! Exercise the installed desktop shell in a disposable native compositor.
use serde_json::{Value, json};
mod keyboard;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn write(path: &Path, value: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path, value)?;
    Ok(())
}
fn save_json(path: &Path, value: &Value) -> Result<()> {
    write(path, format!("{}\n", serde_json::to_string_pretty(value)?))
}
fn read_json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn number(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("{key} missing in {value}")))
}
fn integer(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("{key} missing in {value}")))
}
fn boolean(value: &Value, key: &str) -> Result<bool> {
    value[key]
        .as_bool()
        .ok_or_else(|| fail(format!("{key} missing in {value}")))
}

#[derive(Default)]
struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    assets: Option<PathBuf>,
    click_pointer: Option<PathBuf>,
    drag_pointer: Option<PathBuf>,
    effects: bool,
    desktop_widgets: bool,
    menu_only: bool,
    window_visuals: bool,
    hardware_renderer: bool,
    verify_window_hover: bool,
    corner_reference: Option<PathBuf>,
    theme: String,
    inside: bool,
}
struct Managed(Child);
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() > end {
            return Err(fail(format!("Timed out waiting for {label}: {last}")));
        }
        thread::sleep(Duration::from_millis(150));
    }
}
fn truthy(value: bool) -> Option<()> {
    value.then_some(())
}

struct Driver {
    opt: Options,
    run: PathBuf,
    runtime: PathBuf,
    assets: PathBuf,
    vars: BTreeMap<String, String>,
    processes: Vec<Managed>,
    keyboard: RefCell<Option<keyboard::PhysicalKeyboard>>,
}
struct RgbImage {
    width: usize,
    height: usize,
    bytes: Vec<u8>,
}
fn find_node<'a>(value: &'a Value, predicate: &impl Fn(&Value) -> bool) -> Option<&'a Value> {
    if predicate(value) {
        return Some(value);
    }
    for key in ["nodes", "floating_nodes"] {
        for child in value[key].as_array().into_iter().flatten() {
            if let Some(node) = find_node(child, predicate) {
                return Some(node);
            }
        }
    }
    None
}
mod applications;
mod basic;
mod capture;
mod compositor;
mod corners;
mod drag;
mod driver;
mod finish;
mod launcher;
mod menu;
mod notifications;
mod options;
mod pixels;
mod preferences;
mod processes;
mod providers;
mod release;
mod review;
mod scale;
mod session;
mod settings;
mod setup;
mod studio;
mod tools;
mod views;
mod visuals;
use options::options;
use processes::*;
use session::private_session;
use setup::setup;
mod execute;
fn main() {
    if let Err(error) = run() {
        eprintln!("installed-shell smoke: {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let opt = options()?;
    if !opt.inside {
        return private_session(&opt);
    }
    let driver = setup(opt)?;
    driver.execute()
}

#[path = "../../fixture-support/managed_launch.rs"]
mod managed_launch;
