//! Real private Wayland clipboard consent, history, paste, and failure recovery.
use lumen_native_input_fixtures::{
    Result, Session, copy_tree, ensure, fail, number, pause, round, s, wait,
};
use serde_json::{Value, json};
use std::env;
use std::fs::{self, OpenOptions};
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    producer: PathBuf,
    observer: PathBuf,
    pointer: PathBuf,
    output: PathBuf,
    source: PathBuf,
    effects: bool,
}
fn which(name: &str, path: &str) -> Result<PathBuf> {
    for dir in env::split_paths(path) {
        let p = dir.join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(fail(format!("Missing {name} in launcher PATH")))
}
use supervisor::systemctl_shim;
struct Fixture {
    f: Session,
    opt: Options,
    qml: PathBuf,
    cli: PathBuf,
    ctl: PathBuf,
    pointer: usize,
    producer_number: usize,
}
fn main() {
    let result = (|| -> Result<()> {
        if env::args_os()
            .next()
            .and_then(|v| PathBuf::from(v).file_name().map(|n| n.to_owned()))
            .is_some_and(|n| n == "systemctl")
        {
            return systemctl_shim();
        }
        run(Options::parse()?)
    })();
    if let Err(e) = result {
        eprintln!("clipboard native: {e}");
        std::process::exit(1)
    }
}
fn run(opt: Options) -> Result<()> {
    let mut fixture = Fixture::new(opt)?;
    let result = test(&mut fixture);
    let _ = fixture
        .f
        .capture(&fixture.f.out.join("last-screen.png"), &[]);
    if let Ok(v) = fixture.history() {
        let _ = fs::write(
            fixture.f.out.join("last-history.json"),
            serde_json::to_vec(&v).unwrap_or_default(),
        );
    }
    if let Ok(v) = fixture.state() {
        let _ = fs::write(
            fixture.f.out.join("last-state.json"),
            serde_json::to_vec(&v).unwrap_or_default(),
        );
    }
    if let Ok(v) = fixture.f.tree() {
        let _ = fs::write(
            fixture.f.out.join("last-tree.json"),
            serde_json::to_vec(&v).unwrap_or_default(),
        );
    }
    let _ = fixture.stop();
    result
}
fn has(c: &Fixture, text: &str) -> Result<bool> {
    Ok(c.history()?["entries"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row["text"] == text)))
}
fn empty(c: &Fixture) -> Result<bool> {
    Ok(c.history()?["entries"]
        .as_array()
        .is_some_and(Vec::is_empty))
}
fn clear(c: &mut Fixture) -> Result<()> {
    c.pointer("Clear History")?;
    wait("empty history", 12, || {
        Ok((c.state()?["busy"] == false && empty(c)?).then_some(()))
    })
}
fn watcher_pid(c: &Fixture) -> Result<i32> {
    Ok(fs::read_to_string(c.f.out.join("watcher.pid"))?
        .trim()
        .parse()?)
}
fn test(c: &mut Fixture) -> Result<()> {
    consent::initial(c)?;
    consent::decline(c)?;
    consent::reopen(c)?;
    consent::enable(c)?;
    let alpha_id = consent::select_entry(c)?;
    consent::paste(c)?;
    history::restart(c)?;
    history::captured_copy(c, &alpha_id)?;
    transfers(c)?;
    clipboard_failure_recovery(c)?;
    outcome::report(c)
}
use outcome::proc_start;
fn clipboard_failure_recovery(c: &mut Fixture) -> Result<()> {
    recovery::disable(c)?;
    let observer_pid = recovery::observer(c)?;
    let failure = recovery::stop_failure(c, observer_pid)?;
    recovery::start_failure(c, &failure)?;
    let (marker, unavailable) = recovery::empty_provider(c)?;
    recovery::unsupported(c, &unavailable, &marker)?;
    recovery::supported(c, &marker)?;
    recovery::transient(c, &unavailable, &marker)?;
    recovery::resume(c, &marker)?;
    let old_log = retention::expire(c)?;
    retention::cleanup(c, old_log)
}
#[path = "clipboard/arguments.rs"]
mod arguments;
#[path = "clipboard/consent.rs"]
mod consent;
#[path = "clipboard/controls.rs"]
mod controls;
#[path = "clipboard/history.rs"]
mod history;
#[path = "clipboard/setup.rs"]
mod setup;
#[path = "clipboard/supervisor.rs"]
mod supervisor;

fn transfers(c: &mut Fixture) -> Result<()> {
    history::html(c)?;

    history::markers(c)?;

    history::pending(c)?;

    history::replacement(c)?;

    history::oversize(c)?;

    history::timeout(c)?;

    Ok(())
}
#[path = "clipboard/outcome.rs"]
mod outcome;
#[path = "clipboard/recovery.rs"]
mod recovery;
#[path = "clipboard/retention.rs"]
mod retention;

#[path = "../../../fixture-support/display/pinned.rs"]
mod pinned;
use pinned::Process;
