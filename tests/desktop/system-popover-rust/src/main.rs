//! Native small-output system popover acceptance with Rust-only private providers.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zbus::blocking::{Connection, Proxy};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
#[path = "../../fixture-support/controls/runtime.rs"]
mod runtime;
use runtime::{first_file, launcher_environment, resolve_command, wait};
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    provider: PathBuf,
    output: PathBuf,
    assets: Option<PathBuf>,
    theme: String,
    native_frame: bool,
    effects: bool,
    inside: bool,
}
use arguments::options;
use session::private_session;
struct Managed(Child);
use helpers::{
    add_media_player, calendar_helper, name_owned, notification_helper, screenshot_variation,
};
struct Driver {
    opt: Options,
    vars: BTreeMap<String, String>,
    out: PathBuf,
    runtime: PathBuf,
    fixture: PathBuf,
    processes: Vec<Managed>,
}
fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = setup::environment(&opt)?;
    let copied_assets = setup::assets(&opt, &mut vars)?;
    setup::helpers(&opt, &mut vars)?;
    let fixture = copied_assets.join("shell");
    let output = Command::new("lumen-fixture-providers")
        .arg("isolate")
        .arg(&fixture)
        .arg(&opt.output)
        .env_clear()
        .envs(&vars)
        .output()?;
    require(
        output.status.success(),
        format!(
            "Provider isolation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    let _: Value = serde_json::from_slice(&output.stdout)?;
    setup::audit(&fixture)?;
    let out = opt.output.clone();
    Ok(Driver {
        opt,
        vars,
        out,
        runtime,
        fixture,
        processes: Vec::new(),
    })
}
impl Driver {
    fn start(&mut self) -> Result<()> {
        let provider = fs::canonicalize(&self.opt.provider)?;
        self.launch(&provider, &[], "media-provider.log")?;
        let session = Connection::session()?;
        self.wait_for("MPRIS fixture", || {
            name_owned(&session, "org.lumen.MediaFixture")
        })?;
        add_media_player(&session, "alpha", true)?;
        add_media_player(&session, "beta", false)?;
        self.compositor()?;
        self.launch(Path::new("wtype"), &["-s", "120000"], "keyboard.log")?;
        let fixture = self
            .fixture
            .to_str()
            .ok_or("Non-UTF8 fixture path")?
            .to_owned();
        self.launch(Path::new("quickshell"), &["-p", &fixture], "shell.log")?;
        self.wait_for("popover audit", || Ok(self.ipc("ready", &[])? == "true"))
    }
    fn check(&mut self) -> Result<()> {
        self.start()?;
        let mut checks = Vec::new();
        for name in ["Controls", "Now Playing", "Date", "Calendar", "session"] {
            let snapshots = self.focus(name)?;
            let commands = self.verify(name, &snapshots)?;
            self.controls(name, &snapshots, &commands)?;
            self.commands(name, &commands)?;
            checks.push(json!({"surface":name,"focusedCommands":commands}));
        }
        let log = fs::read_to_string(self.out.join("shell.log"))?;
        for marker in [
            "WARN scene:",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ] {
            require(!log.contains(marker), format!("QML error {marker}: {log}"))?;
        }
        save_json(
            &self.out.join("result.json"),
            &json!({
                "passed":true,"checks":checks,"textScale":1.5,"output":[640,480],
                "providers":"Private synthetic notification/calendar and real private MPRIS services"
            }),
        )?;
        println!("PASS small-output system popover text/reachability");
        Ok(())
    }
}
fn run() -> Result<()> {
    let name = env::args_os()
        .next()
        .and_then(|path| PathBuf::from(path).file_name().map(|v| v.to_os_string()));
    if name.as_deref() == Some(std::ffi::OsStr::new("lumen-calendar")) {
        return calendar_helper();
    }
    if name.as_deref() == Some(std::ffi::OsStr::new("lumen-notification-helper")) {
        return notification_helper();
    }
    let opt = options()?;
    if !opt.inside {
        return private_session();
    }
    setup(opt)?.check()
}
fn main() {
    if let Err(error) = run() {
        eprintln!("system-popover fixture: {error}");
        std::process::exit(1);
    }
}
mod arguments;
mod driver;
mod helpers;
mod session;
mod setup;
mod startup;
mod support;
use support::{copy_tree, pause, read_json, save_json};
mod surfaces;
