#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;
#[path = "../../fixture-support/logged_process.rs"]
mod logged_process;

use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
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
#[derive(Clone)]
pub struct Options {
    pub scenario: String,
    pub output: PathBuf,
    pub source: PathBuf,
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub pointer: PathBuf,
    pub effects: bool,
    pub inside: bool,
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
    pub qml: PathBuf,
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
mod session;
pub use session::private_session;
mod desktop;
mod process;
mod setup;
#[path = "../../fixture-support/shell_assets.rs"]
mod shell_assets;
