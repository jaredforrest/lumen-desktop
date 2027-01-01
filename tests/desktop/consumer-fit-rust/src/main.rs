//! Private Calendar/Files screen-identity fit and state preservation.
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
    sway: PathBuf,
    output: PathBuf,
    native_frame: bool,
    effects: bool,
    inside: bool,
}
struct Managed(Child);
fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn calendar_helper() -> Result<()> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    require(
        request["action"] == "list" || request["action"] == "load",
        "Calendar helper only accepts list/load",
    )?;
    println!(
        "{}",
        json!({"configured":false,"providers":[],"events":[],"days":[],"total":0})
    );
    std::io::stdout().flush()?;
    Ok(())
}
fn package_share() -> Result<PathBuf> {
    Ok(env::current_exe()?
        .parent()
        .ok_or("Fixture bin missing")?
        .parent()
        .ok_or("Fixture prefix missing")?
        .join("share/lumen-consumer-fit-fixture"))
}
fn asset_hashes(root: &Path) -> Result<Value> {
    fn scan(base: &Path, dir: &Path, map: &mut serde_json::Map<String, Value>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = fs::symlink_metadata(&path)?.file_type();
            if kind.is_dir() {
                scan(base, &path, map)?;
            } else if path.is_file() {
                let relative = path.strip_prefix(base)?.to_string_lossy().to_string();
                map.insert(relative, json!(sha256(&fs::read(&path)?)));
            }
        }
        Ok(())
    }
    let mut map = serde_json::Map::new();
    scan(root, root, &mut map)?;
    Ok(Value::Object(map))
}
type Environment = BTreeMap<String, String>;
use driver::*;
#[path = "../../fixture-support/owned_process.rs"]
mod owned_process;
#[path = "../../fixture-support/owned_session.rs"]
mod owned_session;
use owned_process::*;
use session::*;
use setup::run;
fn main() -> Result<()> {
    let name = env::args_os().next().unwrap_or_default();
    if Path::new(&name)
        .file_name()
        .is_some_and(|name| name == "lumen-calendar")
    {
        return calendar_helper();
    }
    let options = options()?;
    if options.inside {
        run(options)
    } else {
        owned_session::private_session("lfit", "consumer-fit")
    }
}
mod cases;
mod driver;
mod process;
mod provenance;
mod session;
mod setup;

#[path = "../../fixture-support/managed_launch.rs"]
mod managed_launch;
