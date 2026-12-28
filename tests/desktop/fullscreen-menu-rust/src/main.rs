//! Native two-output fullscreen menu and input fixture.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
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
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn wait_true(label: &str, mut probe: impl FnMut() -> Result<bool>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if probe().unwrap_or(false) {
            return Ok(());
        }
        if Instant::now() >= end {
            return Err(fail(format!("Timed out: {label}")));
        }
        pause(100);
    }
}
fn first_file(root: &Path, prefix: &str, exclude_lock: bool) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && (!exclude_lock || !name.ends_with(".lock"))
            })
        }))
}
fn nodes<'a>(node: &'a Value, output: &mut Vec<&'a Value>) {
    output.push(node);
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = node[field].as_array() {
            for child in children {
                nodes(child, output);
            }
        }
    }
}
struct Options {
    output: PathBuf,
    source: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    effects: bool,
    inside: bool,
}
use session::private_session;
struct Managed(Child);
impl Managed {
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let end = Instant::now() + Duration::from_secs(3);
        while self.0.try_wait().ok().flatten().is_none() {
            if Instant::now() >= end {
                unsafe {
                    libc::killpg(self.0.id() as i32, libc::SIGKILL);
                }
                break;
            }
            pause(25);
        }
        let _ = self.0.wait();
    }
}
struct Fixture {
    options: Options,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    qml: PathBuf,
    client: PathBuf,
    appearance: PathBuf,
    processes: Vec<Managed>,
    pointer: Option<usize>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for child in self.processes.iter_mut().rev() {
            child.stop();
        }
    }
}
impl Fixture {
    fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let mut values = setup::environment(&options)?;
        setup::settings(&options, &mut values)?;
        let (assets, appearance) = setup::appearance(&options, &mut values)?;
        let (qml, client) = setup::instrument(&options, &assets)?;
        let isolation: Value = serde_json::from_str(&String::from_utf8(
            Command::new("lumen-fixture-providers")
                .args([
                    "isolate",
                    assets.join("shell").to_str().ok_or("Shell path")?,
                    options.output.to_str().ok_or("Output path")?,
                ])
                .env_clear()
                .envs(&values)
                .output()?
                .stdout,
        )?)?;
        save(&options.output.join("provider-isolation.json"), &isolation)?;
        Ok(Self {
            options,
            env: values,
            runtime,
            qml,
            client,
            appearance,
            processes: Vec::new(),
            pointer: None,
        })
    }
}
fn all_bars(state: &Value, mut predicate: impl FnMut(&Value) -> bool) -> bool {
    state["bars"]
        .as_array()
        .is_some_and(|bars| !bars.is_empty() && bars.iter().all(&mut predicate))
}
fn visible_zone(row: &Value, visible: bool, zone: i64) -> bool {
    row["visible"] == visible && row["zone"] == zone
}
fn counts_plus(before: &Value, after: &Value, field: &str) -> bool {
    after[field].as_i64() == before[field].as_i64().map(|v| v + 1)
}
fn run(mut f: Fixture) -> Result<()> {
    let mut checks = workflows::desktop_behavior(&mut f)?;
    let id = workflows::automatic_behavior(&mut f, &mut checks)?;
    workflows::live_preferences(&mut f, &mut checks, id)?;
    workflows::output_removal(&mut f, &mut checks, id)?;
    migration::results(&mut f, &mut checks)
}
fn main() -> Result<()> {
    let options = Options::parse()?;
    if !options.inside {
        private_session()
    } else {
        run(Fixture::new(options)?)
    }
}
mod arguments;
mod automatic;
mod desktop;
mod input;
mod migration;
mod observation;
mod policy;
mod process;
mod screenshots;
mod session;
mod setup;
mod windows;
mod workflows;
