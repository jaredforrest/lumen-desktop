//! Real private Orca command provider and native compositor lock authority.
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::symlink;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use zbus::{Connection, interface};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SERVICE: &str = "org.gnome.Orca.Service";
const BASE: &str = "/org/gnome/Orca/Service/";
use orca::serve;
struct Processes(Vec<Child>);
impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
use session::private_bus;
struct SwayServer {
    stopping: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    peers: Arc<Mutex<Vec<JoinHandle<()>>>>,
}
use client::{LockState, command_env, commands, run_client, write_state};
fn expect(ok: bool, detail: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(detail.into()) }
}
async fn run(disabled: PathBuf, enabled: PathBuf, output: PathBuf) -> Result<()> {
    fs::create_dir(&output)?;
    let private = tempfile::Builder::new()
        .prefix("lumen-reader-provider-")
        .tempdir()?;
    let root = private.path();
    let current = env::current_exe()?;
    let mut processes = Processes(Vec::new());
    let address = private_bus(&output, root, &current, &mut processes)?;
    let conn = zbus::connection::Builder::address(address.as_str())?
        .build()
        .await?;
    let bus = zbus::Proxy::new(
        &conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await?;
    let activatable: Vec<String> = bus.call("ListActivatableNames", &()).await?;
    expect(
        activatable == ["org.freedesktop.DBus"],
        "Private reader bus can activate host services",
    )?;
    write_state(root, LockState::Unlocked, 1)?;
    let _sway = SwayServer::start(root)?;
    let mut checks = Vec::new();
    cases::guardrails(&disabled, &enabled, root, &address, &mut checks)?;
    session::launch(&output, root, &current, &mut processes, &address)?;
    exercise(&enabled, root, &address, &mut checks)?;
    let result = json!({"passed":true,"checks":checks,"commands":commands(root)?});
    fs::write(
        output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    println!("PASS private reader provider {} checks", checks.len());
    Ok(())
}
#[tokio::main]
async fn main() -> Result<()> {
    if daemon_mode() {
        return guard_daemon();
    }
    run_mode().await
}
mod cases;
mod client;
#[path = "../../fixture-support/providers/guard.rs"]
mod guard;
mod orca;
mod session;
use guard::guard_daemon;
mod sway;

fn exercise(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    cases::authority(enabled, root, address, checks)?;
    cases::unknown(enabled, root, address, checks)?;
    cases::transition(enabled, root, address, checks)?;
    cases::timeout(enabled, root, address, checks)?;
    cases::missing(enabled, root, address, checks)?;
    cases::retired(enabled, root, address, checks)?;
    Ok(())
}

fn daemon_mode() -> bool {
    env::args_os().next().is_some_and(|name| {
        Path::new(&name)
            .file_name()
            .is_some_and(|base| base == "dbus-daemon")
    })
}

async fn serve_mode(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let root = PathBuf::from(args.next().ok_or("--serve requires root")?);
    expect(args.next().is_none(), "Unexpected provider argument")?;
    return serve(root).await;
}

async fn run_mode() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut disabled = None;
    let mut enabled = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--serve") if disabled.is_none() && enabled.is_none() && output.is_none() => {
                return serve_mode(args).await;
            }
            Some("--disabled") => disabled = Some(PathBuf::from(args.next().ok_or("--disabled requires path")?)),
            Some("--enabled") => enabled = Some(PathBuf::from(args.next().ok_or("--enabled requires path")?)),
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("--output requires path")?)),
            _ => return Err("usage: lumen-reader-commands-provider-fixture --disabled PACKAGE --enabled PACKAGE \
                --output NEW-DIRECTORY".into()),
        }
    }
    run(
        disabled.ok_or("--disabled is required")?,
        enabled.ok_or("--enabled is required")?,
        output.ok_or("--output is required")?,
    )
    .await
}
