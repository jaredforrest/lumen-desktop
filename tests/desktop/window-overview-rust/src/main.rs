//! Captured overview identity, delayed backend replies, and retired target authority.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn integer(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing {key} in {value}")))
}
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
}
struct PrivateRoot(PathBuf);
impl PrivateRoot {
    fn new() -> Result<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = Path::new("/tmp").join(format!("lov-{}-{nonce}", std::process::id()));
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
struct Fixture {
    output: PathBuf,
    private: PrivateRoot,
    values: BTreeMap<String, String>,
    scene: PathBuf,
    processes: Vec<Managed>,
}
type Environment = BTreeMap<String, String>;
use checks::run;
use gate::*;
use process::*;
use session::*;
fn main() {
    let invoked = env::args_os().next().unwrap_or_default();
    let is_gate = Path::new(&invoked)
        .file_name()
        .is_some_and(|name| name == "lumen-window-overview");
    if is_gate {
        match gate() {
            Ok(code) => std::process::exit(code),
            Err(error) => {
                eprintln!("Overview backend gate: {error}");
                std::process::exit(1);
            }
        }
    }
    if let Err(error) = options().and_then(run) {
        eprintln!("Overview lifecycle fixture: {error}");
        std::process::exit(1);
    }
}
mod checks;
mod client;
mod environment;
mod gate;
#[path = "../../fixture-support/isolated_session.rs"]
mod isolated;
use isolated::first_file;
mod process;
mod retired;
mod session;
mod startup;
