//! Exercise enlarged Settings focus, scrolling, and pointer activation.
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
    output: PathBuf,
    assets: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
use arguments::options;
use session::private_session;
struct Managed(Child);
use driver::Driver;
const WINDOW_TITLE: &str = "System Settings";
const CONTROL_LABEL: &str = "Settings";
use paint::{focus_visible, screenshot_moments};
use setup::setup;
impl Driver {
    fn appearance(&self, palette: &str, scale: f64) -> Result<()> {
        let palettes = read_json(&self.out.join("assets/appearance/palette.json"))?;
        let pending = self.out.join("appearance.new");
        save_json(
            &pending,
            &json!({
                "font":palettes["font"],"palette":palettes[palette],
                "preferences":{"textScale":scale}
            }),
        )?;
        fs::rename(pending, self.out.join("appearance.json"))?;
        Ok(())
    }
    fn start(&mut self) -> Result<()> {
        self.compositor()?;
        self.input()?;
        let node = self.window()?;
        let id = node["id"].as_i64().ok_or("Settings native ID missing")?;
        self.call(
            "swaymsg",
            &[&format!(
                "[con_id={id}] resize set width 480 px height 320 px"
            )],
        )?;
        self.wait_for("480x320 Settings window", || {
            let state = self.state()?;
            Ok(state["width"] == 480 && state["height"] == 320)
        })?;
        Ok(())
    }
    fn check(&mut self) -> Result<()> {
        self.start()?;
        let mut checks = Vec::new();
        self.tab(&mut checks)?;
        self.reverse(&mut checks)?;
        self.live_resize(&mut checks)?;
        self.sidebar(&mut checks)?;
        self.accent()?;
        self.choices()?;
        self.dark(&mut checks)?;
        self.verify_paint()?;
        self.report(&mut checks)
    }
}
fn run() -> Result<()> {
    let opt = options()?;
    if !opt.inside {
        return private_session();
    }
    setup(opt)?.check()
}
fn main() {
    if let Err(error) = run() {
        eprintln!("text-sizing fixture: {error}");
        std::process::exit(1);
    }
}
mod arguments;
#[path = "../../fixture-support/controls/window.rs"]
mod driver;
#[path = "../../fixture-support/controls/keyboard.rs"]
mod keyboard;
mod navigation;
mod paint;
mod session;
mod setup;
mod startup;
#[path = "../../fixture-support/controls/tree.rs"]
mod support;
mod theme;
