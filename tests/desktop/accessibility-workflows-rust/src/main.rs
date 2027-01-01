//! Private AT-SPI acceptance. QML assets exercise installed controls through the wire protocol.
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
mod reader;
impl Opt {
    fn extra(&self, key: &str) -> Result<PathBuf> {
        Ok(PathBuf::from(
            self.extras.get(key).ok_or(format!("{key} required"))?,
        ))
    }
}
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn fail(s: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    s.into().into()
}
fn ensure(ok: bool, label: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(label)) }
}
include!("../../fixture-support/accessibility/harness.rs");
#[path = "../../fixture-support/accessibility/assets.rs"]
mod assets;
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
use isolation::outer;
fn run() -> Result<i32> {
    let opt = Opt::parse()?;
    if !opt.inside {
        return outer(opt);
    }
    let mut h = Harness::new(opt)?;
    match h.opt.mode.as_str() {
        "action-metadata" => h.action_metadata()?,
        "screen-reader-input" => h.screen_reader_input()?,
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
mod isolation;
#[path = "../../fixture-support/accessibility/options.rs"]
mod options;
#[path = "../../fixture-support/accessibility/session.rs"]
mod session;
#[path = "../../fixture-support/accessibility/shell.rs"]
mod shell;
#[path = "../../fixture-support/accessibility/startup.rs"]
mod startup;
