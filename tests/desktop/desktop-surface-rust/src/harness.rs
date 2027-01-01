#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;
#[path = "../../fixture-support/logged_process.rs"]
mod logged_process;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[path = "../../fixture-support/harness_checks.rs"]
mod checks;
pub use checks::{Result, fail, pause, require, save};
pub fn wait_true(label: &str, mut probe: impl FnMut() -> Result<bool>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if probe().unwrap_or(false) {
            return Ok(());
        }
        if Instant::now() >= end {
            return Err(fail(format!("Timed out: {label}")));
        }
        pause(75);
    }
}
pub use options::Options;
pub fn private_session() -> Result<()> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = PathBuf::from(format!("/tmp/lds-{}-{nanos}", std::process::id()));
    fs::create_dir(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let mut command = Command::new(env!("LUMEN_FIXTURE_DBUS_RUN_SESSION"));
    command.arg("--").arg(env::current_exe()?);
    command
        .args(env::args_os().skip(1))
        .arg("--inside")
        .env("LUMEN_PRIVATE_SURFACE_ROOT", &root)
        .env("HOME", &root)
        .env("XDG_RUNTIME_DIR", &root);
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        command.env_remove(name);
    }
    let status = command.status();
    let _ = fs::remove_dir_all(&root);
    require(status?.success(), "Private desktop surface fixture failed")
}
pub struct Managed(pub Child);
impl Managed {
    pub fn stop(&mut self) {
        child_group::stop(&mut self.0, Duration::from_secs(5));
    }
}
pub struct Fixture {
    pub options: Options,
    pub env: BTreeMap<String, String>,
    pub runtime: PathBuf,
    pub assets: PathBuf,
    pub desktop: PathBuf,
    pub processes: Vec<Managed>,
    pub pointer: Option<usize>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for child in self.processes.iter_mut().rev() {
            child.stop();
        }
    }
}
impl Fixture {
    pub fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let (mut values, assets) = environment::launcher(&options)?;
        environment::headless(&options, &mut values)?;
        environment::features(&options, &mut values)?;
        let desktop = environment::prepare(&options, &runtime, &mut values, &assets)?;
        Ok(Self {
            options,
            env: values,
            runtime,
            assets,
            desktop,
            processes: Vec::new(),
            pointer: None,
        })
    }
}
mod commands;
mod environment;
mod options;
