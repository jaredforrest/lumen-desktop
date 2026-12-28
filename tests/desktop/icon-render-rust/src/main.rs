//! Private native icon catalogue: four output scales and six appearance profiles.
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::BufRead;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn error(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(error(message)) }
}
fn text(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?)
}
fn write_json(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn number() -> Result<u128> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos())
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn wait<T>(name: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(25);
    loop {
        if let Ok(Some(value)) = probe() {
            return Ok(value);
        }
        if Instant::now() >= end {
            return Err(error(format!("UI readiness timed out: {name}")));
        }
        pause(100);
    }
}
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let dest = target.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &dest)?;
        } else if path.is_file() {
            fs::copy(&path, &dest)?;
        }
    }
    Ok(())
}
fn read_env0(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for row in bytes.split(|v| *v == 0) {
        if let Some(i) = row.iter().position(|v| *v == b'=') {
            map.insert(
                String::from_utf8(row[..i].to_vec())?,
                String::from_utf8(row[i + 1..].to_vec())?,
            );
        }
    }
    Ok(map)
}
#[derive(Clone)]
struct Opt {
    assets: PathBuf,
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    inside: bool,
}
struct Managed(Child);
impl Managed {
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let end = Instant::now() + Duration::from_secs(5);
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
    opt: Opt,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    qml: PathBuf,
    shell: PathBuf,
    processes: Vec<Managed>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for p in self.processes.iter_mut().rev() {
            p.stop();
        }
    }
}
const FIXTURE_PROVIDERS: &str = "lumen-fixture-providers";
mod bootstrap;
mod coverage;
mod grid;
mod image;
mod options;
mod process;
mod sample;
mod session;
mod setup;
use coverage::*;
mod run;
use bootstrap::bootstrap_check;
use grid::grid_painted;
use image::*;
use run::run;
use sample::variant_sample;
use session::*;
fn main() -> Result<()> {
    let argv0 = env::args_os().next().unwrap_or_default();
    let name = Path::new(&argv0)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if name == "dbus-run-session" {
        return fake_bus();
    }
    if name == "lumen-calendar" {
        return fake_calendar();
    }
    if env::args().any(|v| v == "--bootstrap-check") {
        return bootstrap_check();
    }
    let opt = Opt::parse()?;
    if !opt.inside {
        private_entry(&opt)
    } else {
        run(opt)
    }
}
