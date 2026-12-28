//! Patterned material hierarchy using production consumers in full private isolation.
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(s: impl Into<String>) -> Box<dyn Error> {
    s.into().into()
}
fn ensure(b: bool, s: impl Into<String>) -> Result<()> {
    if b { Ok(()) } else { Err(fail(s)) }
}
fn save(p: &Path, v: &Value) -> Result<()> {
    fs::write(p, format!("{}\n", serde_json::to_string_pretty(v)?))?;
    Ok(())
}
fn sha(p: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(p)?)))
}
fn shabytes(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn s(p: &Path) -> Result<&str> {
    p.to_str().ok_or_else(|| fail("Non-UTF8 path"))
}
fn n(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .ok_or_else(|| fail(format!("Missing {k}: {v}")))
}
fn round(v: f64) -> i64 {
    v.round_ties_even() as i64
}
fn wait<T>(label: &str, mut f: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match f() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(e) => last = e.to_string(),
        }
        if Instant::now() >= end {
            return Err(fail(format!("Timed out: {label}: {last}")));
        }
        thread::sleep(Duration::from_millis(40));
    }
}
fn nodes<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(v);
    for k in ["nodes", "floating_nodes"] {
        if let Some(rows) = v[k].as_array() {
            for row in rows {
                nodes(row, out)
            }
        }
    }
}
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let from = item.path();
        let to = dst.join(item.file_name());
        let meta = fs::symlink_metadata(&from)?;
        if meta.is_dir() {
            copy_tree(&from, &to)?
        } else if meta.file_type().is_symlink() {
            symlink(fs::read_link(&from)?, &to)?
        } else if meta.is_file() {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
fn installed(p: &Path) -> Result<PathBuf> {
    let p = p.canonicalize()?;
    ensure(
        p.starts_with("/nix/store") && p.exists(),
        "Pinned immutable fixture dependency required",
    )?;
    Ok(p)
}
#[derive(Clone)]
struct Opt {
    source: PathBuf,
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    font: PathBuf,
    mesa: PathBuf,
    effects: bool,
    inside: bool,
    revision: String,
}
struct Managed(Child);
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let end = Instant::now() + Duration::from_secs(5);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() > end {
                    unsafe {
                        libc::killpg(self.0.id() as i32, libc::SIGKILL);
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(30));
            }
            let _ = self.0.wait();
        }
    }
}
struct Fixture {
    opt: Opt,
    env: BTreeMap<String, String>,
    processes: Vec<Managed>,
    qml: PathBuf,
    appearance: PathBuf,
    palette: Value,
    results: Vec<Value>,
}
type Environment = BTreeMap<String, String>;
type Point = (f64, f64);
mod desktop;
mod image;
mod options;
mod paint;
mod provenance;
mod run;
mod samples;
mod setup;
use image::*;
use options::outer;
use paint::{Capture, origin};
fn main() -> Result<()> {
    let opt = Opt::parse()?;
    if !opt.inside {
        outer(opt)
    } else {
        let mut f = Fixture::new(opt)?;
        f.run()
    }
}
