//! Real keyboard switcher acceptance against isolated and installed shells.
mod held_keyboard;
mod installed;
mod layout;
mod model;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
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
fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn pause(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(e) => last = e.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out: {label}: {last}")));
        }
        pause(50);
    }
}
fn first(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .find(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with(prefix) && !n.ends_with(suffix)
            })
        }))
}
fn nodes<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for c in children {
                nodes(c, out);
            }
        }
    }
}
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let e = entry?;
        let src = e.path();
        let dst = to.join(e.file_name());
        let kind = fs::symlink_metadata(&src)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(&src)?, &dst)?;
        } else if kind.is_dir() {
            copy_tree(&src, &dst)?;
        } else if kind.is_file() {
            fs::copy(&src, &dst)?;
            let mut p = fs::metadata(&dst)?.permissions();
            p.set_mode(p.mode() | 0o200);
            fs::set_permissions(&dst, p)?;
        } else {
            return Err(fail(format!("Unsupported asset {}", src.display())));
        }
    }
    Ok(())
}
fn which(name: &str, vars: &BTreeMap<String, String>) -> Result<PathBuf> {
    let path = vars.get("PATH").ok_or("PATH missing")?;
    for dir in env::split_paths(path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("Program unavailable: {name}")))
}
struct PrivateRoot(PathBuf);
impl PrivateRoot {
    fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir = PathBuf::from("/tmp").join(format!(
            "lsw-{}-{}",
            std::process::id(),
            stamp % 1_000_000_000
        ));
        fs::create_dir(&dir)?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        Ok(Self(dir))
    }
}
impl Drop for PrivateRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Managed(Child);
impl Managed {
    fn stop(&mut self) -> Result<()> {
        if self.0.try_wait()?.is_none() {
            unsafe { libc::killpg(self.0.id() as i32, libc::SIGTERM) };
            let deadline = Instant::now() + Duration::from_secs(4);
            while self.0.try_wait()?.is_none() {
                if Instant::now() >= deadline {
                    unsafe { libc::killpg(self.0.id() as i32, libc::SIGKILL) };
                    self.0.wait()?;
                    break;
                }
                pause(30);
            }
        }
        Ok(())
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
struct Options {
    scenario: String,
    launcher: Option<PathBuf>,
    action: Option<PathBuf>,
    sway: PathBuf,
    wtype: PathBuf,
    keyboard: Option<PathBuf>,
    output: PathBuf,
    effects: bool,
}
struct Context {
    opt: Options,
    root: PrivateRoot,
    vars: BTreeMap<String, String>,
    swaymsg: PathBuf,
    procs: Vec<Managed>,
}
mod context;
mod session;
use session::{options, setup};
fn main() -> Result<()> {
    let opt = options()?;
    let scenario = opt.scenario.clone();
    let mut ctx = setup(opt)?;
    if scenario == "model" {
        model::run(&mut ctx)
    } else {
        installed::run(&mut ctx)
    }
}
