//! Private AT-SPI acceptance. QML assets exercise installed controls through the wire protocol.
use pyo3::exceptions::PyDeprecationWarning;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyModule};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Runtime};
use zbus::{Connection, Proxy};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn fail(s: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    s.into().into()
}
fn ensure(ok: bool, label: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(label)) }
}
use callbacks::method_callback;
use closures::{Mode, closures};
use gio::{closure_calls, closure_server};
use python::{assert_deprecated_alias, configure_python, find_action};
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn wait<T>(label: &str, mut predicate: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(Some(value)) = predicate() {
            return Ok(value);
        }
        if Instant::now() > end {
            return Err(fail(format!("Timed out {label}")));
        }
        thread::sleep(Duration::from_millis(25));
    }
}
#[derive(Clone)]
struct Opt {
    mode: String,
    atspi: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    inside: bool,
    extras: BTreeMap<String, String>,
    effects: bool,
}
struct ChildProcess(Child);
impl Drop for ChildProcess {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let signalled = unsafe { libc::killpg(self.0.id() as i32, libc::SIGTERM) == 0 };
            if !signalled {
                let _ = self.0.kill();
            }
        }
        let _ = self.0.wait();
    }
}
struct Harness {
    opt: Opt,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    processes: Vec<ChildProcess>,
    a11y: Option<Connection>,
    rt: Runtime,
}
impl Harness {
    fn find_named(&self, a11y: &Connection, name: &str) -> Result<Option<(String, String)>> {
        let mut pending = std::collections::VecDeque::from([(
            "org.a11y.atspi.Registry".to_string(),
            "/org/a11y/atspi/accessible/root".to_string(),
        )]);
        let mut seen = std::collections::HashSet::new();
        while let Some(reference) = pending.pop_front() {
            if !seen.insert(reference.clone()) || reference.1 == "/org/a11y/atspi/null" {
                continue;
            }
            if seen.len() > 1000 {
                return Err(fail("AT-SPI tree bound"));
            }
            let found = self.rt.block_on(async {
                let proxy = Proxy::new(
                    a11y,
                    reference.0.as_str(),
                    reference.1.as_str(),
                    "org.freedesktop.DBus.Properties",
                )
                .await?;
                let value: zbus::zvariant::OwnedValue = proxy
                    .call("Get", &("org.a11y.atspi.Accessible", "Name"))
                    .await?;
                zbus::Result::Ok(
                    String::try_from(value)
                        .map_err(|error| zbus::Error::Failure(error.to_string()))?,
                )
            });
            if found.ok().as_deref() == Some(name) {
                return Ok(Some(reference));
            }
            let children: Result<Vec<(String, zbus::zvariant::OwnedObjectPath)>> =
                self.rt.block_on(async {
                    let proxy = Proxy::new(
                        a11y,
                        reference.0.as_str(),
                        reference.1.as_str(),
                        "org.a11y.atspi.Accessible",
                    )
                    .await?;
                    Ok(proxy.call("GetChildren", &()).await?)
                });
            if let Ok(children) = children {
                pending.extend(
                    children
                        .into_iter()
                        .map(|(owner, path)| (owner, path.to_string())),
                );
            }
        }
        Ok(None)
    }
}
use isolation::outer;
fn run() -> Result<i32> {
    if env::args().nth(1).as_deref() == Some("closures") {
        let args: Vec<_> = env::args_os().skip(2).collect();
        let output = args
            .windows(2)
            .find(|pair| pair[0] == "--output")
            .map(|pair| PathBuf::from(&pair[1]))
            .ok_or("closures --output required")?;
        let inside = args.iter().any(|arg| arg == "--inside");
        let serve = args.iter().any(|arg| arg == "--serve");
        let mode = if serve {
            Mode::Serve
        } else if inside {
            Mode::Inside
        } else {
            Mode::PrivateBus
        };
        return closures(&output, mode);
    }
    let opt = Opt::parse()?;
    if !opt.inside {
        return outer(opt);
    }
    let mut h = Harness::new(opt)?;
    match h.opt.mode.as_str() {
        "action-metadata" => h.action_metadata()?,
        other => return Err(fail(format!("Unimplemented accessibility mode: {other}"))),
    }
    Ok(0)
}
fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1)
        }
    }
}
mod action;
mod callbacks;
mod closures;
mod gio;
mod isolation;
mod options;
mod python;
#[path = "../../fixture-support/accessibility/session.rs"]
mod session;
#[path = "../../fixture-support/accessibility/shell.rs"]
mod shell;
#[path = "../../fixture-support/accessibility/startup.rs"]
mod startup;
