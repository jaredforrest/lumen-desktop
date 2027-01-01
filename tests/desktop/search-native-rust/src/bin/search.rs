//! Native launcher search lifecycle: production index with a Rust delivery gate.
use lumen_search_native_fixture::{
    Raster, Result, Session, copy_tree, ensure, fail, pause, round, s, sha_bytes, sha_file, wait,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

fn append(path: &Path, value: &Value) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)?;
    writeln!(f, "{value}")?;
    Ok(())
}
fn stat_start(pid: u32) -> Result<String> {
    Ok(fs::read_to_string(format!("/proc/{pid}/stat"))?
        .rsplit_once(") ")
        .ok_or("proc stat")?
        .1
        .split_whitespace()
        .nth(19)
        .ok_or("proc start")?
        .to_owned())
}
fn output() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var("SEARCH_AUDIT_OUTPUT")?))
}
fn sink() -> Result<()> {
    let out = output()?;
    let args = env::args().skip(1).collect::<Vec<_>>();
    append(&out.join("opened.jsonl"), &json!(args))?;
    let marker = out.join("external.pid");
    if !marker.exists() {
        let child = Command::new("sleep")
            .arg("120")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        fs::write(marker, child.id().to_string())?;
        std::mem::forget(child)
    }
    Ok(())
}
#[path = "search/capture.rs"]
mod capture;
#[path = "search/checks.rs"]
mod checks;
#[path = "search/deadlines.rs"]
mod deadlines;
#[path = "search/driver.rs"]
mod driver;
#[path = "search/preview.rs"]
mod preview;
#[path = "search/provider.rs"]
mod provider;
#[path = "search/queries.rs"]
mod queries;
#[path = "search/quota.rs"]
mod quota;
#[path = "search/setup.rs"]
mod setup;
#[path = "search/transport.rs"]
mod transport;
use checks::run_checks;
use setup::setup;
use transport::gate;
#[path = "../../../fixture-support/display/pointer.rs"]
mod pointer;
use pointer::Opt;
fn files(root: &Path) -> Result<Vec<Value>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    Ok(fs::read_to_string(root)?
        .lines()
        .map(serde_json::from_str)
        .collect::<std::result::Result<Vec<_>, _>>()?)
}
fn tree_node(node: &Value, pid: u32) -> Option<Value> {
    if node["pid"].as_u64() == Some(pid as u64)
        && node["name"] == "Search Lifecycle Fixture"
        && node["app_id"] == "org.quickshell"
        && node["rect"]["width"].as_i64().unwrap_or(0) > 0
        && node["rect"]["height"].as_i64().unwrap_or(0) > 0
    {
        return Some(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(n) = tree_node(child, pid) {
                return Some(n);
            }
        }
    }
    None
}
fn png(path: &Path, rgb: [u8; 3]) -> Result<()> {
    Raster {
        width: 4,
        height: 4,
        pixels: rgb.repeat(16),
    }
    .save(path)
}
fn uri(path: &Path) -> String {
    format!(
        "file://{}",
        s(path)
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace(';', "%3B")
            .replace('é', "%C3%A9")
    )
}
struct Test {
    f: Session,
    o: Opt,
    docs: PathBuf,
    qml: PathBuf,
    pointer: usize,
    window: i64,
    checks: Vec<&'static str>,
}
fn main() {
    let result = (|| -> Result<()> {
        let name = env::args_os()
            .next()
            .and_then(|v| PathBuf::from(v).file_name().map(|s| s.to_owned()));
        if name.as_ref().is_some_and(|v| v == "xdg-open") {
            return sink();
        }
        if name.is_some_and(|v| v == "search-gate") {
            return gate();
        }
        let o = Opt::parse("search option")?;
        let mut t = setup(o)?;
        run_checks(&mut t)?;
        Ok(())
    })();
    if let Err(e) = result {
        eprintln!("Search native fixture: {e}");
        std::process::exit(1)
    }
}

#[path = "../../../fixture-support/display/pinned.rs"]
mod pinned;
use pinned::Process;
