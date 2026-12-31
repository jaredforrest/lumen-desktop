//! Private native preferred-client Zoom, placement restore and titlebar gestures.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(s: impl Into<String>) -> Box<dyn Error> {
    s.into().into()
}
fn ensure(ok: bool, s: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(s)) }
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
use support::{nodes, wait};
fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(fs::read(path)?);
    for module in [
        "arguments.rs",
        "commands.rs",
        "constraints.rs",
        "placement.rs",
        "rapid.rs",
        "sandbox.rs",
        "session.rs",
        "startup.rs",
        "support.rs",
        "titlebar.rs",
    ] {
        hash.update(fs::read(path.with_file_name(module))?);
    }
    Ok(format!("{:x}", hash.finalize()))
}
use support::{first_file, integer, monotonic_ns};
#[derive(Clone)]
struct Opt {
    source: PathBuf,
    output: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    egl_vendor: Option<PathBuf>,
    effects: bool,
    rapid: bool,
    inside: bool,
    revision: String,
    parent_net: String,
}
use sandbox::outer;
fn string_path(p: &Path) -> Result<&str> {
    p.to_str().ok_or_else(|| fail("Non-UTF8 path"))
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
    records: Vec<Value>,
    qml: PathBuf,
    pointer_index: Option<usize>,
    owner_index: Option<usize>,
    cid: i64,
    owner_pid: i64,
    identity: String,
    before: Value,
}
fn main() -> Result<()> {
    let o = Opt::parse()?;
    if !o.inside {
        outer(o)
    } else {
        let mut f = Fixture::new(o)?;
        f.start()?;
        if let Err(error) = run(&mut f) {
            let _ = save(&f.opt.output.join("failed-records.json"), &json!(f.records));
            if let Ok(tree) = f.tree() {
                let _ = save(&f.opt.output.join("failed-tree.json"), &tree);
            }
            return Err(error);
        }
        Ok(())
    }
}
fn run(f: &mut Fixture) -> Result<()> {
    placement_cases(f)?;
    titlebar::actions(f)?;
    constraint_cases(f)?;
    report(f)
}
mod arguments;
mod commands;
mod constraints;
mod placement;
mod rapid;
mod sandbox;
mod session;
mod startup;
mod titlebar;

fn report(f: &mut Fixture) -> Result<()> {
    if f.opt.effects {
        let log = fs::read_to_string(f.opt.output.join("compositor.log"))?;
        ensure(
            [
                "Creating scenefx FX renderer",
                "GL renderer: llvmpipe",
                "FX RENDERER: Shaders Initialized Successfully",
                "Trying udmabuf allocator",
                "Created GL FBO for buffer",
            ]
            .iter()
            .all(|s| log.contains(s)),
            "Software effects renderer proof missing",
        )?;
    }
    let helper = env::split_paths(&f.env.get("PATH").ok_or("Fixture PATH absent")?)
        .map(|p| p.join("lumen-window-geometry"))
        .find(|p| p.is_file())
        .ok_or("Geometry helper absent")?
        .canonicalize()?;
    let exe = Path::new("/source/tests/desktop/preferred-zoom-rust/src/main.rs");
    save(
        &f.opt.output.join("result.json"),
        &json!({"passed":true,"source":f.opt.revision,"isolation":{"nonRoot":true,"privateNetwork":true,
                    "privateTerminal":true,"hardwareAbsent":true,"oldRootDetached":true},"helper":helper,
                "checks":f.records,"launcher":f.opt.launcher,"compositor":f.opt.sway,"effects":f.opt.effects,
                "fixtureSha256":digest(exe)?,
                "limitations":
                    ["Same-user preferred-size registration is a presentation contract, not a security boundary",
                    "Physical titlebar gestures cover each preference once; no third-party preferred-size inference"]}),
    )?;
    Ok(())
}

fn placement_cases(f: &mut Fixture) -> Result<()> {
    let before = f.reset()?;
    f.before = before.clone();
    placement::unregistered(f, &before)?;
    placement::foreign(f)?;
    placement::registration(f)?;
    let zoom = placement::zoom(f, &before)?;
    placement::fill(f, &before, &zoom)?;
    placement::restore(f, &before)?;
    if f.opt.rapid {
        rapid::commands(f, &before)?;
        rapid::paused_owner(f)?;
        let (resize_identity, original_client) = rapid::client_fill(f)?;
        rapid::client_restore(f, &resize_identity, &original_client)?;
        rapid::client_resize(f)?;
    }
    Ok(())
}

fn constraint_cases(f: &mut Fixture) -> Result<()> {
    constraints::small_output(f)?;
    constraints::shrink(f)?;
    constraints::minimum(f)?;
    constraints::rename(f)?;
    constraints::invalid(f)?;
    constraints::oversize(f)?;
    Ok(())
}
mod support;
