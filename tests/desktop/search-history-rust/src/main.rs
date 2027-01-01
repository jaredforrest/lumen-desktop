//! Native search-history routing and concurrency fixture.
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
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
    app_launcher: PathBuf,
    sway: PathBuf,
    pointer_tool: PathBuf,
    output: PathBuf,
    effects: bool,
    inside: bool,
}
struct Managed(Child);
mod checks;
mod clearing;
mod driver;
mod process;
mod queries;
mod restart;
mod session;
mod setup;
mod transforms;
mod transport;
use checks::run;
use driver::*;
#[path = "../../fixture-support/owned_process.rs"]
mod owned_process;
#[path = "../../fixture-support/owned_session.rs"]
mod owned_session;
use owned_process::*;
use session::*;
use setup::setup;
use transport::*;
type Environment = BTreeMap<String, String>;
const FIXTURE_PROVIDERS: &str = "lumen-fixture-providers";
fn main() -> Result<()> {
    let name = env::args_os().next().unwrap_or_default();
    let name = Path::new(&name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    match name.as_ref() {
        "systemctl-private" => locator(),
        "fallback-observer" => fallback(),
        _ => {
            if env::args().nth(1).as_deref() == Some("transport") {
                transport()
            } else {
                let options = options()?;
                if options.inside {
                    run(options)
                } else {
                    private_session()
                }
            }
        }
    }
}

#[path = "../../fixture-support/managed_launch.rs"]
mod managed_launch;
