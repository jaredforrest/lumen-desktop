//! Real UPower D-Bus transitions on a private, activation-free bus.
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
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
const NAME: &str = "org.freedesktop.UPower";
const ROOT: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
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
fn snapshot(root: &Path, address: &str, binary: &Path) -> Result<Value> {
    let mut command = Command::new(binary);
    command_env(&mut command, root, address);
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "power probe failed: {}",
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
async fn run(output: PathBuf) -> Result<()> {
    fs::create_dir(&output)?;
    let private = tempfile::Builder::new()
        .prefix("lumen-power-bus-")
        .tempdir()?;
    let root = private.path();
    let mut processes = Processes(Vec::new());
    let daemon = env::var_os("LUMEN_DBUS_DAEMON")
        .map(PathBuf::from)
        .unwrap_or_else(|| "dbus-daemon".into());
    let binary = env::var_os("LUMEN_POWER_STATUS_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| "lumen-power-status".into());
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
    let mut checks = cases::transitions(root, &binary, &address, &conn).await?;
    cases::loss(root, &binary, &address, &conn, &mut checks).await?;
    launch(2, &mut processes)?;
    cases::replacement(root, &binary, &address, &conn, &mut checks).await?;
    fs::write(
        output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&json!({
                "passed":true,"privateSystemBus":true,"activationFree":true,"explicitBusConfiguration":true,
                "scope":"Real D-Bus facts and service lifecycle; no physical battery acceptance","checks":checks
            }))?
        ),
    )?;
    println!("PASS private power provider transitions, owner loss and replacement");
    Ok(())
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
    match args.next().as_deref() {
        Some(value) if value == "--serve" && args.next().is_none() => serve().await,
        Some(value) if value == "--output" => {
            let output = PathBuf::from(args.next().ok_or("--output requires a path")?);
            expect(args.next().is_none(), "Unexpected argument")?;
            run(output).await
        }
        _ => Err("usage: lumen-power-provider-fixture --output NEW-DIRECTORY".into()),
    }
}
mod authority;
mod cases;
mod provider;
mod session;
