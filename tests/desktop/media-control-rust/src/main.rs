//! Exercise native media controls against private MPRIS and AT-SPI services.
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
use zbus::blocking::{Connection as BusConnection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[path = "../../fixture-support/controls/helpers.rs"]
mod helpers;
use helpers::{fail, number, pause, read_json, require, save_json};
#[path = "../../fixture-support/controls/asset_tree.rs"]
mod asset_tree;
use asset_tree::copy_tree;
#[path = "../../fixture-support/controls/runtime.rs"]
mod runtime;
use runtime::{first_file, launcher_environment, resolve_command, wait};
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    pointer_tool: PathBuf,
    provider: PathBuf,
    atspi: PathBuf,
    output: PathBuf,
    assets: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
use arguments::options;
use session::private_session;
struct Managed(Child);
struct Driver {
    opt: Options,
    vars: BTreeMap<String, String>,
    runtime: PathBuf,
    out: PathBuf,
    qml: PathBuf,
    processes: Vec<Managed>,
    pointer: Option<Managed>,
}
use services::screenshot_moments;
use setup::setup;
const CONTROL_NAME: &str = "org.lumen.MediaFixture";
const CONTROL_PATH: &str = "/org/lumen/MediaFixture";
use services::{
    accessible, control_add, control_calls, control_configure, control_remove, name_owned,
};
impl Driver {
    fn selected(&self) -> Result<String> {
        Ok(self.state()?["selected"].as_str().unwrap_or("").to_owned())
    }
    fn start(&mut self) -> Result<(BusConnection, BusConnection)> {
        let atspi = fs::canonicalize(&self.opt.atspi)?;
        self.launch(
            &atspi.join("libexec/at-spi-bus-launcher"),
            &["--launch-immediately"],
            "a11y-bus.log",
        )?;
        let session = BusConnection::session()?;
        self.wait_for("AT-SPI bus", || name_owned(&session, "org.a11y.Bus"))?;
        let status = Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")?;
        status.set_property("IsEnabled", true)?;
        let a11y_service = Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
        let address: String = a11y_service.call("GetAddress", &())?;
        self.vars
            .insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
        let a11y = zbus::blocking::connection::Builder::address(address.as_str())?.build()?;
        self.launch(
            &atspi.join("libexec/at-spi2-registryd"),
            &[],
            "registry.log",
        )?;
        self.wait_for("AT-SPI registry", || {
            name_owned(&a11y, "org.a11y.atspi.Registry")
        })?;
        self.launch_provider(&session)?;
        self.compositor()?;
        self.launch_shell()?;
        Ok((session, a11y))
    }
}
impl Driver {
    fn check(&mut self) -> Result<()> {
        let (session, a11y) = self.start()?;
        let mut checks = Vec::new();
        self.players(&session, &mut checks)?;
        let control = Proxy::new(&session, CONTROL_NAME, CONTROL_PATH, CONTROL_NAME)?;
        self.choose(&session, &mut checks, &control)?;
        self.transport(&session, &a11y, &mut checks)?;
        self.capabilities(&session, &mut checks)?;
        self.replay(&session, &mut checks, &control)?;
        self.report(&session, &mut checks)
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
        eprintln!("media-control fixture: {error}");
        std::process::exit(1);
    }
}
mod arguments;
mod capabilities;
mod chooser;
mod conclusion;
mod driver;
mod journeys;
mod players;
mod replay;
mod services;
mod session;
mod setup;
mod startup;
mod transport;
