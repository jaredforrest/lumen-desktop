//! Real Files main/utility ownership in a disposable native Qt session.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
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
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn save_json(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}

struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    full_shell: bool,
    effects: bool,
    inside: bool,
}
mod checks;
struct Managed(Child);
mod process;
mod session;
mod setup;
mod shell;
use checks::{ready, state};
#[path = "../../fixture-support/owned_process.rs"]
mod owned_process;
#[path = "../../fixture-support/owned_session.rs"]
mod owned_session;
use owned_process::*;
use session::*;
use setup::run;
type Environment = BTreeMap<String, String>;
const FIXTURE_PROVIDERS: &str = "lumen-fixture-providers";
fn main() -> Result<()> {
    let options = options()?;
    if options.inside {
        run(options)
    } else {
        owned_session::private_session("lown", "owned-window")
    }
}

#[path = "../../fixture-support/managed_launch.rs"]
mod managed_launch;
