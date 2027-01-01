//! Paint vivid content at declared owned content boundaries in a private session.
mod frame_boundary;

use frame_boundary::{outside_frame, raster_origin};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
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
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= end {
            return Err(fail(format!(
                "Bounded native condition failed: {label}: {last}"
            )));
        }
        pause(50);
    }
}
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for row in fs::read_dir(source)? {
        let row = row?;
        let path = row.path();
        let destination = target.join(row.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination)?;
        } else if path.is_file() {
            fs::copy(path, destination)?;
        }
    }
    Ok(())
}
fn all_nodes<'a>(node: &'a Value, result: &mut Vec<&'a Value>) {
    result.push(node);
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = node[field].as_array() {
            for child in children {
                all_nodes(child, result);
            }
        }
    }
}
fn number(value: &Value) -> Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| fail(format!("Missing number: {value}")))
}
fn integer(value: &Value) -> Result<i64> {
    value
        .as_i64()
        .ok_or_else(|| fail(format!("Missing integer: {value}")))
}
fn boolean(value: &Value) -> Result<bool> {
    value
        .as_bool()
        .ok_or_else(|| fail(format!("Missing boolean: {value}")))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn asset_hashes(root: &Path) -> Result<Value> {
    fn visit(root: &Path, at: &Path, values: &mut serde_json::Map<String, Value>) -> Result<()> {
        for row in fs::read_dir(at)? {
            let row = row?;
            let path = row.path();
            if path.is_dir() {
                visit(root, &path, values)?;
            } else if path.is_file() {
                values.insert(
                    path.strip_prefix(root)?.to_string_lossy().into_owned(),
                    json!(hash(&fs::read(path)?)),
                );
            }
        }
        Ok(())
    }
    let mut values = serde_json::Map::new();
    visit(root, root, &mut values)?;
    Ok(Value::Object(values))
}

struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    source: PathBuf,
    pointer: PathBuf,
    effects: bool,
    native_frame: bool,
    backend: String,
}
struct Managed {
    child: Child,
    argv: Vec<String>,
}
impl Managed {
    fn stop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.child.id() as i32, libc::SIGTERM);
            }
            let end = Instant::now() + Duration::from_secs(5);
            while self.child.try_wait().ok().flatten().is_none() {
                if Instant::now() >= end {
                    unsafe {
                        libc::killpg(self.child.id() as i32, libc::SIGKILL);
                    }
                    break;
                }
                pause(30);
            }
            let _ = self.child.wait();
        }
    }
}
struct Fixture {
    options: Options,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    qml: PathBuf,
    assets: PathBuf,
    processes: Vec<Managed>,
    pointer: Option<usize>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let status=self.processes.iter_mut().map(|p|json!({"argv":p.argv,
                    "returncode":p.child.try_wait().ok().flatten().and_then(|s|s.code())})).collect::<Vec<_>>();
        let _ = save(
            &self.options.output.join("process-status.json"),
            &json!(status),
        );
        for child in self.processes.iter_mut().rev() {
            child.stop();
        }
        let _ = fs::remove_dir_all(&self.runtime);
    }
}
struct Capture {
    width: usize,
    height: usize,
    channels: usize,
    data: Vec<u8>,
}
type Environment = BTreeMap<String, String>;
type Positions = BTreeMap<i64, Value>;
mod capture;
mod cases;
mod desktop;
mod duplicate;
mod fit;
mod input;
mod literal;
mod options;
mod outputs_fit;
mod process;
mod run;
mod scene;
mod setup;
use capture::*;
use run::run;
use scene::Scene;
fn main() -> Result<()> {
    run(Options::parse()?)
}

#[path = "../../fixture-support/headless.rs"]
mod headless;
