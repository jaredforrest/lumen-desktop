//! Native Files Trash confirmation, partial outcomes and retained restart evidence.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}

struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    effects: bool,
    inside: bool,
}
struct Children(Vec<Child>);
fn quote_path(path: &Path) -> String {
    let mut encoded = String::new();
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
fn trash_item(trash: &Path, home: &Path, name: &str) -> Result<PathBuf> {
    let file = trash.join("files").join(name);
    fs::write(&file, format!("disposable {name}"))?;
    let info = trash.join("info").join(format!("{name}.trashinfo"));
    fs::write(
        &info,
        format!("[Trash Info]\nPath={}\n", quote_path(&home.join(name))),
    )?;
    fs::set_permissions(info, fs::Permissions::from_mode(0o600))?;
    Ok(file)
}
struct Fixture {
    envs: BTreeMap<String, String>,
    qml: PathBuf,
    out: PathBuf,
}
fn last_operation(state: &Value) -> Option<&Value> {
    state["operations"].as_array()?.last()
}
fn sha(path: &Path) -> Result<String> {
    Ok(hex::encode(Sha256::digest(fs::read(path)?)))
}
use checks::inner;
use copy_assets::{call, copy_tree};
use process::*;
use session::*;
type Environment = BTreeMap<String, String>;
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("trash confirmation: {error}");
        std::process::exit(1);
    }
}
mod checks;
mod client;
mod confirmation;
mod process;
use wayland_sockets::{first_match, first_wayland};
#[path = "../../fixture-support/copy_assets.rs"]
mod copy_assets;
#[path = "../../fixture-support/wayland_sockets.rs"]
mod wayland_sockets;

mod provenance;
mod report;
mod session;
mod startup;
