//! Native two-output widget catalogue and crash recovery acceptance.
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
        pause(50);
    }
}
struct Options {
    output: PathBuf,
    source: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    theme: String,
    effects: bool,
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
        let end = Instant::now() + Duration::from_secs(4);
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
    fn kill(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGKILL);
            }
        }
        let _ = self.0.wait();
    }
}
struct Fixture {
    options: Options,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    qml: PathBuf,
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
type Identity = (Value, Value);
use checks::run;
use geometry::*;
use session::private_session;
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        run(options)
    } else {
        private_session()
    }
}
mod checks;
mod clock;
mod driver;
mod editor;
mod geometry;
mod recovery;
mod session;
mod setup;
