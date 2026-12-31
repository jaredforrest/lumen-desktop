//! Real NetworkManager D-Bus transitions on a private, activation-free bus.
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::time::sleep;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, interface};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const NAME: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const WIFI: &str = "/device/wifi";
const ETHERNET: &str = "/device/ethernet";
use provider::serve;
use session::guard_daemon;
struct Processes(Vec<Child>);
impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
fn command_env(command: &mut Command, root: &Path, address: &str) {
    command
        .env("HOME", root)
        .env("XDG_RUNTIME_DIR", root)
        .env("DBUS_SYSTEM_BUS_ADDRESS", address)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/absent-session", root.display()),
        );
    for part in ["CONFIG", "STATE", "CACHE", "DATA"] {
        command.env(format!("XDG_{part}_HOME"), root.join(part.to_lowercase()));
    }
}
fn snapshot(root: &Path, address: &str, binary: &Path, interface: Option<&str>) -> Result<Value> {
    let mut command = Command::new(binary);
    command_env(&mut command, root, address);
    if let Some(interface) = interface {
        command.arg(interface);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    child
        .stdin
        .take()
        .ok_or("Missing client stdin")?
        .write_all(b"{\"available\":true,\"state\":\"COMPLETED\"}")?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "connectivity probe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}
use authority::{set_case, wait_owner};
fn expect(value: bool, detail: &str) -> Result<()> {
    if value { Ok(()) } else { Err(detail.into()) }
}
async fn run(output: PathBuf, binary: PathBuf) -> Result<()> {
    fs::create_dir(&output)?;
    let private = tempfile::Builder::new()
        .prefix("lumen-connectivity-")
        .tempdir()?;
    let root = private.path();
    let mut processes = Processes(Vec::new());
    let daemon = env::var_os("LUMEN_DBUS_DAEMON")
        .map(PathBuf::from)
        .unwrap_or_else(|| "dbus-daemon".into());
    let current = env::current_exe()?;
    let command = session::bus_command(&output, root, &daemon, &current)?;
    let address = session::start_bus(&mut processes, command)?;
    let conn = authority::connect(&address).await?;
    let launch = |index: u8, processes: &mut Processes| -> Result<()> {
        let mut cmd = Command::new(&current);
        cmd.arg("--serve");
        command_env(&mut cmd, root, &address);
        cmd.stdout(File::create(output.join(format!("provider-{index}.log")))?)
            .stderr(Stdio::null());
        processes.0.push(cmd.spawn()?);
        Ok(())
    };
    launch(1, &mut processes)?;
    wait_owner(&conn, true).await?;
    let records = cases::transitions(&binary, root, &address, &conn).await?;
    cases::owner_loss(&binary, root, &mut processes, &address, &conn).await?;
    launch(2, &mut processes)?;
    cases::replacement(&binary, root, &mut processes, &address, &conn).await?;
    cases::unavailable(&binary, root, &mut processes, &address)?;
    cases::report(&output, &records)
}
#[tokio::main]
async fn main() -> Result<()> {
    if env::args_os().next().is_some_and(|name| {
        Path::new(&name)
            .file_name()
            .is_some_and(|base| base == "dbus-daemon")
    }) {
        return guard_daemon();
    }
    let mut args = env::args_os().skip(1);
    let mut output = None;
    let mut client = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--serve") if output.is_none() && client.is_none() && args.next().is_none() => return serve().await,
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("--output requires a path")?)),
            Some("--client") => client = Some(PathBuf::from(args.next().ok_or("--client requires a path")?)),
            _ => return Err("usage: lumen-network-connectivity-provider-fixture --output NEW-DIRECTORY --client BINARY"
                    .into()),
        }
    }
    run(
        output.ok_or("--output is required")?,
        client.ok_or("--client is required")?,
    )
    .await
}
mod authority;
mod cases;
mod provider;
mod session;
