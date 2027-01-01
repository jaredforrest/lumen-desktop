use lumen_spaces::{Policy, Result, display_runtime, windows};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn sway(args: &[&str]) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("5s")
        .arg("swaymsg")
        .arg("-r")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Compositor command failed".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}
fn membership_command(operation: &str) -> Result<lumen_spaces::projection::CommandOutcome> {
    if !operation.starts_with("lumen_projection ") {
        command(operation)?;
        return Ok(lumen_spaces::projection::CommandOutcome::Applied);
    }
    let output = Command::new("timeout")
        .arg("5s")
        .arg("swaymsg")
        .arg("-r")
        .arg(operation)
        .output()
        .map_err(|e| e.to_string())?;
    lumen_spaces::projection::checked_reply(output.status.code(), &output.stdout)
}
fn command(command: &str) -> Result<()> {
    let reply = sway(&[command])?;
    if !reply
        .as_array()
        .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|row| row["success"] == true))
    {
        return Err("Compositor rejected desktop command".into());
    }
    Ok(())
}
fn refresh(policy: &mut Policy) -> Result<()> {
    let workspaces = sway(&["-t", "get_workspaces"])?;
    let outputs = sway(&["-t", "get_outputs"])?;
    policy.reconcile(
        workspaces
            .as_array()
            .ok_or("Invalid compositor workspaces")?,
        outputs.as_array().ok_or("Invalid compositor outputs")?,
    )?;
    policy.display_status = Some(
        display_runtime::synchronize(policy, &mut |args| sway(args), None)
            .unwrap_or_else(|error| json!({"available":false,"applied":false,"error":error})),
    );
    Ok(())
}
fn epoch(path: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    // SAFETY: getuid takes no arguments and returns the real UID for the Sway socket check.
    if !metadata.file_type().is_socket() || metadata.uid() != unsafe { libc::getuid() } {
        return Err("Compositor endpoint is not an owned socket".into());
    }
    let time = metadata.ctime() as i128 * 1_000_000_000 + metadata.ctime_nsec() as i128;
    let raw = format!("{}:{}:{time}", metadata.dev(), metadata.ino());
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes()))[..24].to_owned())
}
fn socket() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("SWAYSOCK").ok_or("No supported compositor session")?,
    ))
}
fn receive(stream: &mut UnixStream) -> Result<(u32, Value)> {
    let mut header = [0_u8; 14];
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    if &header[..6] != b"i3-ipc" {
        return Err("Invalid compositor protocol".into());
    }
    let size = u32::from_le_bytes(
        header[6..10]
            .try_into()
            .map_err(|_| "Invalid compositor frame")?,
    ) as usize;
    let kind = u32::from_le_bytes(
        header[10..14]
            .try_into()
            .map_err(|_| "Invalid compositor frame")?,
    );
    if size > 16 * 1024 * 1024 {
        return Err("Compositor response exceeds limit".into());
    }
    let mut body = vec![0_u8; size];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    let value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok((kind, value))
}
fn send(stream: &mut UnixStream, kind: u32, value: &str) -> Result<()> {
    let data = value.as_bytes();
    let len = u32::try_from(data.len()).map_err(|_| "Compositor request exceeds limit")?;
    stream
        .write_all(b"i3-ipc")
        .and_then(|_| stream.write_all(&len.to_le_bytes()))
        .and_then(|_| stream.write_all(&kind.to_le_bytes()))
        .and_then(|_| stream.write_all(data))
        .map_err(|e| e.to_string())
}
fn place(policy: &Policy, node: &Value) -> Result<Value> {
    let result = policy.destination(node);
    if result["status"] == "available" {
        let id = node["id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or("Invalid compositor window identity")?;
        let workspace = result["workspace"]
            .as_str()
            .ok_or("Invalid assignment workspace")?;
        let mut operation = format!(
            "[con_id={id}] move container to workspace {}",
            json!(workspace)
        );
        if let Some(output) = result["recreate_on_output"].as_str() {
            operation.push_str(&format!(
                "; [con_id={id}] move workspace to output {}",
                json!(output)
            ));
        }
        command(&operation)?;
    }
    Ok(result)
}
mod watch;
use watch::run_watch;
fn run() -> Result<()> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let state = state_path(&mut args)?;
    let action = args
        .first()
        .map(String::as_str)
        .ok_or("Missing desktop command")?;
    let mut policy = Policy::open(state)?;
    if action == "watch" {
        return run_watch(policy);
    }
    refresh(&mut policy)?;
    match action {
        "status" => println!("{}", policy.status()),
        "ordering" => cli::ordering(&mut policy, &args)?,
        "assign" => assign(&mut policy, &args)?,
        "switch" => switch(&policy, &args)?,
        _ => return Err("Unsupported desktop command".into()),
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
mod cli;
use cli::{assign, state_path, switch};
