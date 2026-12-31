use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(s: impl Into<String>) -> Box<dyn Error> {
    s.into().into()
}
fn ensure(v: bool, label: impl Into<String>) -> Result<()> {
    if v { Ok(()) } else { Err(fail(label)) }
}
fn save(path: &Path, v: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(v)?))?;
    Ok(())
}
fn load(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn wait<T>(label: &str, mut f: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let until = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    loop {
        match f() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => (),
            Err(e) => last = e.to_string(),
        }
        if Instant::now() > until {
            return Err(fail(format!("Timed out: {label}: {last}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
fn check(label: &str, mut f: impl FnMut() -> Result<bool>) -> Result<()> {
    wait(label, || Ok(f()?.then_some(())))
}
#[derive(Clone)]
struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    atspi: PathBuf,
    quickshell: PathBuf,
    full_shell: bool,
    inside: bool,
}
struct ChildProcess(Child);
impl Drop for ChildProcess {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let _ = self.0.wait();
    }
}
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let from = item.path();
        let to = dst.join(item.file_name());
        let ty = fs::symlink_metadata(&from)?.file_type();
        if ty.is_dir() {
            copy_tree(&from, &to)?
        } else if ty.is_symlink() {
            symlink(fs::read_link(from)?, to)?
        } else if ty.is_file() {
            fs::copy(from, &to)?;
            let mut p = fs::metadata(&to)?.permissions();
            p.set_mode(p.mode() | 0o200);
            fs::set_permissions(to, p)?;
        }
    }
    Ok(())
}
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Ref(String, OwnedObjectPath);
#[derive(Clone)]
struct Row {
    reference: Ref,
    name: String,
    description: String,
    role: String,
    focused: bool,
    checked: bool,
    focusable: bool,
    showing: bool,
    selected: bool,
    enabled: bool,
    sensitive: bool,
}
impl Row {
    fn json(&self) -> Value {
        json!({"name":self.name,"description":self.description,"role":self.role,"focused":self.focused,
                "checked":self.checked,"focusable":self.focusable,"showing":self.showing,"selected":self.selected,
                "enabled":self.enabled,"sensitive":self.sensitive})
    }
}
struct Fixture {
    o: Options,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    source: PathBuf,
    dir: PathBuf,
    children: Vec<ChildProcess>,
    a11y: Option<Connection>,
    bus_address: String,
    expected_stale: HashSet<String>,
    events: Vec<Value>,
}
mod actions;
mod confirmation;
mod controls;
mod desktop;
mod dock;
mod events;
mod finish;
mod focus;
mod full;
mod groups;
mod options;
mod results;
mod run;
mod session;
mod setup;
mod tree;
mod widgets;
use session::*;
fn main() -> Result<()> {
    let name = env::args_os().next().unwrap_or_default();
    let name = Path::new(&name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if name == "lumen-window-overview" {
        return overview_helper();
    }
    if name == "lumen-calendar" {
        return calendar_helper();
    }
    let o = Options::parse()?;
    if !o.inside {
        return private_session(&o);
    }
    let mut f = Fixture::new(o)?;
    f.run()
}
