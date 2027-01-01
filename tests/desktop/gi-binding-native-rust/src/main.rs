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
include!("../../fixture-support/accessibility/harness.rs");
#[path = "../../fixture-support/accessibility/assets.rs"]
mod assets;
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
#[path = "../../fixture-support/accessibility/options.rs"]
mod options;
mod python;
#[path = "../../fixture-support/accessibility/session.rs"]
mod session;
#[path = "../../fixture-support/accessibility/shell.rs"]
mod shell;
#[path = "../../fixture-support/accessibility/startup.rs"]
mod startup;
