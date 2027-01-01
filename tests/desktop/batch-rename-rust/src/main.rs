//! Real Files batch-rename dialog with physical pointer and keyboard input.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};
#[path = "../../fixture-support/files_session.rs"]
mod files_session;
use files_session::{Result, fail, nodes, require};
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    output: PathBuf,
    effects: bool,
    inside: bool,
}
use arguments::options;
use session::outer;
fn call(program: &str, args: &[&str], envs: &BTreeMap<String, String>) -> Result<String> {
    let output = Command::new("timeout")
        .arg("10s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(envs)
        .output()?;
    require(
        output.status.success(),
        &format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
struct Children(Vec<Child>);
use discovery::wait;
struct Fixture {
    envs: BTreeMap<String, String>,
    qml: PathBuf,
    docs: PathBuf,
    out: PathBuf,
}
fn names(folder: &Path) -> Result<Vec<String>> {
    let mut names = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}
fn sha(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}
fn asset_hashes(
    folder: &Path,
    relative: &Path,
    result: &mut BTreeMap<String, String>,
) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let name = relative.join(entry.file_name());
        if path.is_dir() {
            asset_hashes(&path, &name, result)?;
        } else {
            result.insert(name.display().to_string(), sha(&fs::read(path)?));
        }
    }
    Ok(())
}
fn inner(options: &Options) -> Result<()> {
    let (envs, runtime) = setup::environment(options)?;
    let (fixture, assets) = setup::prepare(options, envs)?;
    let mut children = Children(Vec::new());
    let mut checks = Vec::new();
    let (fixture, pointer) = launch(options, &runtime, fixture, &mut children)?;
    let latency = scenarios(&fixture, &mut children, &mut checks, pointer)?;
    report(options, &assets, &fixture, &mut checks, latency)
}
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("batch rename: {error}");
        std::process::exit(1);
    }
}
mod arguments;
mod children;
mod desktop;
mod discovery;
mod fixture;
mod rename;
mod session;
mod setup;

fn launch(
    options: &Options,
    runtime: &std::path::Path,
    fixture: Fixture,
    children: &mut Children,
) -> Result<(Fixture, usize)> {
    files_session::jobs("file operations socket", runtime, &fixture, children)?;
    let mut fixture = fixture;
    files_session::compositor(
        "Wayland name missing",
        options,
        runtime,
        &mut fixture,
        children,
    )?;
    desktop::window(&fixture, children)?;
    let pointer = desktop::input(options, &fixture, children)?;
    Ok((fixture, pointer))
}

fn scenarios(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<&'static str>,
    pointer: usize,
) -> Result<f64> {
    rename::preview(fixture, children, checks, pointer)?;
    let latency = rename::confirm(fixture, checks)?;
    rename::escape(fixture, children, checks, pointer)?;
    rename::replaced(fixture, children, checks, pointer)?;
    rename::close_rejection(fixture, children, pointer)?;
    rename::collision(fixture, children, checks, pointer)?;
    Ok(latency)
}

fn report(
    options: &Options,
    assets: &std::path::Path,
    fixture: &Fixture,
    checks: &mut Vec<&'static str>,
    latency: f64,
) -> Result<()> {
    let log = fs::read_to_string(fixture.out.join("shell.log"))?;
    for marker in [
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
        "Accessible attached property must",
    ] {
        require(!log.contains(marker), "QML emitted a runtime error")?;
    }
    let revision = call("git", &["rev-parse", "HEAD"], &fixture.envs)?;
    let mut hashes = BTreeMap::new();
    asset_hashes(assets, Path::new(""), &mut hashes)?;
    let source_hash = sha(concat!(
        include_str!("main.rs"),
        include_str!("../../fixture-support/files_session.rs"),
        include_str!("../../fixture-support/group_cleanup.rs"),
        include_str!("arguments.rs"),
        include_str!("children.rs"),
        include_str!("desktop.rs"),
        include_str!("discovery.rs"),
        include_str!("fixture.rs"),
        include_str!("rename.rs"),
        include_str!("session.rs"),
        include_str!("setup.rs"),
        include_str!("../fixture.qml")
    )
    .as_bytes());
    fs::write(
        fixture.out.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"checks":checks,"source":revision,"launcher":options.launcher,"sway":options.sway,
                        "effects":options.effects,"confirmationLatencySeconds":latency,"fixtureSha256":source_hash,
                        "assetsSha256":hashes})
            )?
        ),
    )?;
    println!("PASS native Files batch rename preview, confirmation and atomic rejection");
    Ok(())
}

#[path = "../../fixture-support/headless.rs"]
mod headless;
