//! Painted-content audit of owned shell surfaces in a private Wayland session.
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use walkdir::WalkDir;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[derive(Clone)]
struct Options {
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    source: PathBuf,
    theme: String,
    native_frame: String,
    inside: bool,
}
struct Children(Vec<Child>);
struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}
fn digest_assets(root: &Path) -> Result<String> {
    let mut paths = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|item| item.ok())
        .filter(|item| {
            item.file_type().is_file()
                && matches!(
                    item.path().extension().and_then(|e| e.to_str()),
                    Some("qml" | "svg")
                )
        })
        .map(|item| item.path().to_owned())
        .collect::<Vec<_>>();
    paths.sort();
    let mut digest = Sha256::new();
    for path in paths {
        digest.update(path.strip_prefix(root)?.to_string_lossy().as_bytes());
        digest.update(fs::read(path)?);
    }
    Ok(format!("{:x}", digest.finalize()))
}
fn calendar_stub() -> Result<()> {
    let mut line = String::new();
    io::stdin().read_to_string(&mut line)?;
    let request: Value = serde_json::from_str(line.lines().next().unwrap_or("{}"))?;
    let reply = json!({"configured":false,"events":[],"monthEvents":[],"days":[],"total":0,"providers":[],
            "month":request.get("month"),"date":request.get("selectedDate")});
    println!("{}", reply);
    Ok(())
}
mod assets;
mod audit;
mod panels;
mod pixels;
mod process;
mod session;
mod setup;
use pixels::*;
use process::*;
use session::outer;
use setup::inner;
type Environment = BTreeMap<String, String>;
const FIXTURE_PROVIDERS: &str = "lumen-fixture-providers";
struct Audit<'a> {
    fixture: &'a Path,
    out: &'a Path,
    env: &'a Environment,
    options: &'a Options,
}
fn main() {
    let result = (|| -> Result<()> {
        if env::args_os()
            .next()
            .and_then(|p| PathBuf::from(p).file_name().map(|v| v.to_owned()))
            .is_some_and(|n| n == "lumen-calendar")
        {
            return calendar_stub();
        }
        let options = Options::parse()?;
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("surface matrix: {error}");
        std::process::exit(1)
    }
}
