//! Native frame, layout, desktop reveal, and application frame regression.
use png::{ColorType, Decoder, Transformations};
use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufReader, Write};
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
fn ensure(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn nap(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}
#[derive(Clone)]
struct Options {
    sway: PathBuf,
    launcher: Option<PathBuf>,
    output: PathBuf,
    pointer: PathBuf,
    assets: PathBuf,
    core_only: bool,
    inside: bool,
    effects: bool,
}
use process::{call, output};
use session::outer;
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let until = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(err) => last = err.to_string(),
        };
        if Instant::now() >= until {
            return Err(fail(format!("Timed out waiting for {label}: {last}")));
        }
        nap(100);
    }
}
fn matching(root: &Path, prefix: &str, suffix: &str) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .filter_map(|v| v.ok().map(|v| v.path()))
        .find(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with(prefix) && !n.ends_with(suffix)
            })
        })
}
fn descendants(node: &Value, all: &mut Vec<Value>) {
    if node.get("app_id").is_some_and(|v| !v.is_null())
        || node.get("window").is_some_and(|v| !v.is_null())
    {
        all.push(node.clone());
    }
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = node[field].as_array() {
            for child in children {
                descendants(child, all);
            }
        }
    }
}
struct Children(Vec<Child>);
struct Fixture {
    out: PathBuf,
    env: BTreeMap<String, String>,
    children: Children,
    sway: PathBuf,
    assets: PathBuf,
    pointer: PathBuf,
    effects: bool,
}
impl Fixture {
    fn new(options: &Options) -> Result<Self> {
        let out = fs::canonicalize(&options.output)?;
        let mut env = setup::environment(options, &out)?;
        setup::appearance(options, &out, &mut env)?;
        setup::configuration(options, &out)?;
        Ok(Self {
            out,
            env,
            children: Children(Vec::new()),
            sway: options.sway.clone(),
            assets: options.assets.clone(),
            pointer: options.pointer.clone(),
            effects: options.effects,
        })
    }
}
fn number(node: &Value, key: &str) -> Result<i64> {
    node[key]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing integer {key}: {node}")))
}
fn truth(node: &Value, key: &str) -> bool {
    node[key] == true
}
use pixels::RgbImage;
fn main() {
    let result = (|| -> Result<()> {
        if env::args_os().any(|arg| arg == "--sleep") {
            nap(600_000);
            return Ok(());
        }
        let options = Options::parse()?;
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(e) = result {
        eprintln!("window frames: {e}");
        std::process::exit(1)
    }
}
fn inner(options: &Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (sleeper, original) = workflows::check_native(&mut f)?;
    workflows::check_controls(&mut f, &original)?;
    workflows::check_floating(&mut f, &sleeper)?;
    let before = workflows::check_tiled(&mut f, &sleeper)?;
    workflows::check_desktop(&mut f, &sleeper, &before)?;
    if options.core_only {
        return Ok(());
    }
    full_variant(&mut f, options)
}
fn named_map(nodes: &[Value]) -> BTreeMap<String, Value> {
    nodes
        .iter()
        .filter_map(|n| n["name"].as_str().map(|name| (name.to_owned(), n.clone())))
        .collect()
}
fn rects(nodes: &[Value]) -> BTreeMap<String, Value> {
    nodes
        .iter()
        .filter_map(|n| {
            n["name"]
                .as_str()
                .map(|name| (name.to_owned(), n["rect"].clone()))
        })
        .collect()
}
fn full_variant(f: &mut Fixture, _options: &Options) -> Result<()> {
    apps::gtk(f)?;
    apps::qt(f)?;
    apps::effects(f)?;
    let before = apps::utility(f)?;
    apps::unmanaged(f, &before)?;
    apps::electron(f)?;
    Ok(())
}
mod apps;
mod arguments;
mod desktop;
mod fixture;
mod floating;
mod layout;
mod native;
mod pixels;
mod pointer;
mod process;
mod session;
mod setup;
mod tiled;
mod workflows;
