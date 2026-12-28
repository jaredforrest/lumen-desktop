//! Actual retained-browser workflow inside the private application boundary.
use crate::accessibility_dbus::{self, AccessibilityHost, BusProvider};
use crate::boundary::{Options, Workflow};
use crate::capabilities::Inventory;
use crate::keyboard::PhysicalKeyboard;
use crate::paint::{Image, match_paint};
use crate::portal::{self, PortalHost};
use crate::protocol::PipeTransport;
use crate::server::FixtureServer;
use crate::{Result, fail};
use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

mod bookmarks;
mod capture;
mod chooser;
mod common;
mod compositor;
mod download_controls;
mod downloads;
mod environment;
mod fullscreen;
mod hosts;
mod keyboard_save;
mod library;
mod new_save;
mod outcomes;
mod overwrite;
mod permissions;
mod pointer;
mod private_window;
mod process;
mod providers;
mod session;
mod startup;
mod tabs;

fn ensure(value: bool, message: impl Into<String>) -> Result<()> {
    if value { Ok(()) } else { Err(fail(message)) }
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn text(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?)
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn as_f64(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("missing {key}")))
}
fn as_i64(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("missing {key}")))
}
fn wait<T>(
    label: &str,
    timeout: Duration,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let end = Instant::now() + timeout;
    loop {
        if let Ok(Some(value)) = probe() {
            return Ok(value);
        }
        if Instant::now() >= end {
            return Err(fail(format!("Browser acceptance deadline: {label}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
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
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.wait();
    }
}
pub struct Native {
    pub opt: Options,
    pub env: BTreeMap<String, String>,
    pub out: PathBuf,
    pub runtime: PathBuf,
    processes: Vec<Managed>,
    pub server: Option<FixtureServer>,
    pub browser: Option<PipeTransport>,
    pub keyboard: Option<PhysicalKeyboard>,
    pointer: Option<Managed>,
    pub a11y: Option<BusProvider>,
    pub profile: PathBuf,
    pub downloads: PathBuf,
    pub version: Value,
    pub inventory: Inventory,
    pub target: Value,
    pub session: String,
    pub main: Value,
    pub checks: Vec<String>,
    pub command: Vec<String>,
    chooser_mapped: BTreeMap<i64, Instant>,
    portal_facts: Option<Value>,
    keyboard_route_active: bool,
}
impl Drop for Native {
    fn drop(&mut self) {
        if let Some(keyboard) = self.keyboard.as_mut() {
            let _ = keyboard.close();
        }
        if let Some(browser) = self.browser.take() {
            let _ = browser.close();
        }
        if let Some(pointer) = self.pointer.as_mut() {
            pointer.stop();
        }
        for process in self.processes.iter_mut().rev() {
            process.stop();
        }
    }
}
fn chooser_pixel([r, g, b]: [u8; 3], portal: bool) -> bool {
    let lo = r.min(g).min(b);
    let hi = r.max(g).max(b);
    (lo > 225 && hi - lo < 8)
        || (portal && b > r.saturating_add(60) && b > g.saturating_add(20) && b > 120)
}
pub fn run(options: Options) -> Result<()> {
    let mut fixture = Native::new(options)?;
    fixture.start()?;
    fixture.common()?;
    match fixture.opt.workflow {
        Workflow::Basic => fixture.basic(),
        Workflow::NewSave => fixture.new_save(),
        Workflow::Downloads => fixture.downloads(),
        Workflow::Library => fixture.library(),
        Workflow::Permissions => fixture.permissions(),
        Workflow::PageFullscreen => fixture.page_fullscreen(),
        Workflow::Overwrite => fixture.overwrite(),
        Workflow::KeyboardSave => fixture.keyboard_save(),
    }
}
