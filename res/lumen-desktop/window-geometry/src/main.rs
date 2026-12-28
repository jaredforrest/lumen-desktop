use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
mod owned_geometry;

type Result<T> = std::result::Result<T, String>;
#[derive(Clone)]
struct Row {
    node: Value,
    workspace: Option<Value>,
    presentation_workspace: Option<Value>,
    floating: bool,
}
#[derive(Clone, Copy)]
struct Box4 {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

fn integer(value: &Value, name: &str, minimum: i64) -> Result<i64> {
    value
        .as_i64()
        .filter(|number| *number >= minimum)
        .ok_or_else(|| format!("Invalid {name}"))
}
fn rect(value: &Value, name: &str) -> Result<Box4> {
    if !value.is_object() {
        return Err(format!("Missing {name}"));
    }
    Ok(Box4 {
        x: integer(&value["x"], &format!("{name} x"), i32::MIN as i64)?,
        y: integer(&value["y"], &format!("{name} y"), i32::MIN as i64)?,
        width: integer(&value["width"], &format!("{name} width"), 1)?,
        height: integer(&value["height"], &format!("{name} height"), 1)?,
    })
}
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_i64() != Some(0),
        Value::String(text) => !text.is_empty(),
        Value::Array(rows) => !rows.is_empty(),
        Value::Object(rows) => !rows.is_empty(),
    }
}
fn criterion(value: &str) -> Result<String> {
    if value.is_empty() {
        return Err("Invalid window identity".into());
    }
    Ok(format!(
        "\"\\A{}\\z\"",
        value
            .chars()
            .map(|ch| format!("\\x{{{:x}}}", ch as u32))
            .collect::<String>()
    ))
}

mod lookup;
use lookup::{exact, matching};
mod ipc;
use ipc::{mapped, receive, send};
mod fitting;
use fitting::{fit, preferred};
mod observer;
use observer::owned_watch;
mod arguments;
mod control;
use arguments::arguments;
use control::{execute, watch};
fn run(args: &[&str]) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("4")
        .arg("swaymsg")
        .arg("-r")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("Native geometry request unavailable".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}
fn tree() -> Result<Value> {
    run(&["-t", "get_tree"])
}
fn checked(command: &str) -> Result<()> {
    let reply = run(&[command])?;
    if !reply
        .as_array()
        .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|row| row["success"] == true))
    {
        return Err("Native fit request rejected".into());
    }
    Ok(())
}
fn owner_start(pid: u32) -> Result<u64> {
    let raw =
        std::fs::read_to_string(format!("/proc/{pid}/stat")).map_err(|error| error.to_string())?;
    raw.rsplit_once(") ")
        .and_then(|(_, rest)| rest.split_whitespace().nth(19))
        .and_then(|start| start.parse::<u64>().ok())
        .filter(|start| *start > 0)
        .ok_or("Invalid process start".into())
}
fn socket_identity(path: &Path) -> Result<(u64, u64, i128)> {
    let info = std::fs::metadata(path).map_err(|error| error.to_string())?;
    Ok((
        info.dev(),
        info.ino(),
        info.mtime() as i128 * 1_000_000_000 + info.mtime_nsec() as i128,
    ))
}
fn identity(node: &Value) -> Result<String> {
    let cid = integer(&node["id"], "container id", 1)?;
    let pid = integer(&node["pid"], "owner PID", 1)?;
    let app = criterion(node["app_id"].as_str().ok_or("Invalid window identity")?)?;
    let title = criterion(node["name"].as_str().ok_or("Invalid window identity")?)?;
    Ok(format!("con_id={cid} pid={pid} app_id={app} title={title}"))
}
#[derive(Clone)]
struct Args {
    app: String,
    title: String,
    container: u64,
    watch: bool,
    outer_width: i64,
    outer_height: i64,
    min_width: i64,
    min_height: i64,
    margins: Option<(i64, i64)>,
    preferred: Option<(i64, i64)>,
    owner_key: Option<String>,
    restore_owned: bool,
    observer_token: i64,
}
fn fingerprint(tree: &Value, row: &Row) -> Option<Value> {
    let workspace = row.workspace.as_ref()?;
    let id = workspace["id"].as_i64()?;
    Some(
        json!({"area":{"workspace":id,"output":owned_geometry::output_for(tree,id),"rect":workspace["rect"]},
        "geometry":{"rect":row.node["rect"],"window_rect":row.node["window_rect"],"deco_rect":row.node["deco_rect"]}}),
    )
}
fn main() {
    let result = arguments().and_then(|args| {
        if args.watch {
            watch(&args).map(|()| None)
        } else {
            execute(&args).map(Some)
        }
    });
    match result {
        Ok(Some(value)) => println!("{value}"),
        Ok(None) => (),
        Err(error) => {
            println!("{}", json!({"error":error}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests;
