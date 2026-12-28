//! Shared real compositor, D-Bus, keyboard and pointer harness for group fixtures.
mod desktop_card;
mod desktop_fullscreen;
mod desktop_layer;
mod desktop_transfer;
mod membership;
mod presentation;
mod selector;
mod window_groups;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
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
fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Group fixture timeout: {label}: {last}")));
        }
        pause(40);
    }
}
fn truth(value: &Value) -> bool {
    value == true
}
fn integer(value: &Value) -> Result<i64> {
    value
        .as_i64()
        .ok_or_else(|| fail(format!("Expected integer: {value}")))
}
use files::{copy_tree, first, launcher_env};
struct PrivateRoot(PathBuf);
impl PrivateRoot {
    fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        // Quickshell's Unix IPC socket has a strict path-length limit.
        let path = PathBuf::from("/tmp").join(format!(
            "lng-{}-{}",
            std::process::id(),
            stamp % 1_000_000_000
        ));
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        Ok(Self(path))
    }
}
impl Drop for PrivateRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Managed(Child);
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(4);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() >= deadline {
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
struct Options {
    scenario: String,
    effects: bool,
    launcher: PathBuf,
    sway: PathBuf,
    client: PathBuf,
    pointer: PathBuf,
    locker: PathBuf,
    output: PathBuf,
}
use cli::options;
struct Context {
    opt: Options,
    root: PrivateRoot,
    vars: BTreeMap<String, String>,
    swaymsg: PathBuf,
    qml: PathBuf,
    procs: Vec<Managed>,
    captured: Vec<Value>,
    shell_pid: u32,
    pointer: Option<usize>,
    held: bool,
    position: (f64, f64),
}
impl Drop for Context {
    fn drop(&mut self) {
        // Retire clients before compositor/bus, and every child before its files.
        while let Some(child) = self.procs.pop() {
            drop(child);
        }
    }
}
fn nodes<'a>(node: &'a Value, output: &mut Vec<&'a Value>) {
    output.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, output);
            }
        }
    }
}
fn setup(opt: Options) -> Result<Context> {
    fs::create_dir(&opt.output)?;
    let repo = env::current_dir()?;
    let (root, runtime, vars) = setup::environment(&opt)?;
    let swaymsg = opt
        .sway
        .parent()
        .ok_or("Compositor bin directory missing")?
        .join("swaymsg");
    let qml = root.0.join("shell.qml");
    let mut ctx = Context {
        opt,
        root,
        vars,
        swaymsg,
        qml,
        procs: Vec::new(),
        captured: Vec::new(),
        shell_pid: 0,
        pointer: None,
        held: false,
        position: (0., 0.),
    };
    setup::private_bus(&runtime, &mut ctx)?;
    setup::compositor(&mut ctx)?;
    setup::connect(&runtime, &mut ctx)?;
    setup::clients(&mut ctx)?;
    shell::assets(&repo, &mut ctx)?;
    shell::launch_shell(&mut ctx)?;
    Ok(ctx)
}
fn main() -> Result<()> {
    let opt = options()?;
    let scenario = opt.scenario.clone();
    let mut ctx = if scenario == "window-groups" {
        window_groups::setup(opt)?
    } else {
        setup(opt)?
    };
    match scenario.as_str() {
        "desktop-transfer-layer" => desktop_layer::run(&mut ctx),
        "desktop-transfer-unsupported" => desktop_transfer::unsupported(&mut ctx),
        "desktop-transfer" => desktop_transfer::run(&mut ctx),
        "selector" => selector::run(&mut ctx),
        "presentation" => presentation::run(&mut ctx),
        "window-groups" => window_groups::run(&mut ctx),
        _ => membership::run(&mut ctx),
    }
}
mod cli;
mod commands;
mod files;
mod input;
mod setup;
mod shell;
