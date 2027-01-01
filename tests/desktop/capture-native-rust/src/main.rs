//! Full installed capture menu against a private, real PipeWire graph.
use lumen_capture_native_fixture::graph::Graph;
use lumen_native_input_fixtures::{
    Result, Session, copy_tree, ensure, s, sha_bytes, sha_file, wait,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
#[derive(Default)]
struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    pipewire: PathBuf,
    shim: PathBuf,
    atspi: PathBuf,
    output: PathBuf,
    source: PathBuf,
    egl: Option<PathBuf>,
    effects: bool,
    inside: bool,
    parent_net: Option<String>,
    source_revision: Option<String>,
}
use access::{bus, named, owned, save, state};
use isolation::outer;
fn main() -> Result<()> {
    let o = Options::parse()?;
    if o.inside { inside(&o) } else { outer(&o) }
}
mod probes;
use probes::{MENU_PROBE, SHELL_PROBE};
const CLIENT_QML: &str = "import Quickshell\nimport QtQuick\nShellRoot {FloatingWindow {visible:true;title:\"Capture \
    return target\";implicitWidth:500;implicitHeight:320;Rectangle {anchors.fill:parent;color:\"#334455\";TextInput \
    {anchors.centerIn:parent;focus:true;text:\"Synthetic return target\"}}}}";
const CHECKS: [&str; 10] = [
    "empty private real graph has no capture dot and no global idle assertion",
    "real synthetic PipeWire link drives production capture indicator",
    "physical indicator opens actual measured capture report",
    "Escape returns exact pre-popup native window focus",
    "production Control Centre keyboard button opens the same report",
    "crowded narrow output retains separate indicator/menu bounds and clipped report viewport",
    "actual graph unlink retires observation and dot",
    "held exact provider child causes natural stale expiry and dot removal",
    "fresh generation recovers real graph",
    "provider disappearance fails unavailable without retaining a positive dot",
];
use menu::{available, click, client, escape, report};
fn inside(o: &Options) -> Result<()> {
    runtime::check_sandbox(o)?;
    runtime::check_renderer(o)?;
    let mut f = runtime::private_session(o)?;
    let mut graph = Graph::new(&o.pipewire, f.root.path(), &f.out, f.env.clone());
    graph.start()?;
    graph.prepare()?;
    let session = runtime::launch_bus(o, &mut f)?;
    let service = Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
    let accessibility = runtime::registry(o, &mut f, &service)?;
    let shell = prepare_shell(o, &mut f)?;
    let (routes, mut checks, row) =
        open_controls(o, &mut f, &mut graph, &accessibility, &shell)?;
    let component = Proxy::new(
        &accessibility,
        row.0.as_str(),
        row.1.as_str(),
        "org.a11y.atspi.Component",
    )?;
    routing::focus(&mut f, &routes, &mut checks, &component)?;
    routing::narrow(&mut f, &routes, &mut checks)?;
    check_recovery(&mut f, &mut graph, &shell, &mut checks)?;
    evidence::write(o, &mut f, &mut checks)
}
mod access;
mod arguments;
mod assets;
mod desktop;
mod evidence;
mod isolation;
mod menu;
mod recovery;
mod routing;
mod runtime;

fn prepare_shell(o: &Options, f: &mut Session) -> Result<PathBuf> {
    let (assets, shell) = assets::install(o, f)?;
    f.call(
        "lumen-fixture-providers",
        &["isolate", &s(&shell), &s(&f.out)],
    )?;
    assets::instrument(f, &shell)?;
    assets::path(o, f)?;
    assets::appearance(f, &assets)?;
    Ok(shell)
}

struct Routes<'a> {
    accessibility: &'a Connection,
    shell: &'a std::path::Path,
    pointer: usize,
    client_pid: u32,
    con_id: u64,
}

fn open_controls<'a>(
    o: &Options,
    f: &mut Session,
    graph: &mut Graph,
    accessibility: &'a Connection,
    shell: &'a std::path::Path,
) -> Result<(Routes<'a>, Vec<&'static str>, (String, OwnedObjectPath))> {
    let pointer = desktop::compositor(o, f)?;
    let (client_pid, con_id) = desktop::launch_client(f, shell)?;
    let routes = Routes { accessibility, shell, pointer, client_pid, con_id };
    let mut checks = Vec::new();
    desktop::empty_bar(f, shell, &mut checks)?;
    desktop::link(f, graph, shell, &mut checks)?;
    routing::indicator(f, &routes, &mut checks)?;
    let row = routing::control_center(f, accessibility, shell, pointer)?;
    Ok((routes, checks, row))
}

fn check_recovery(
    f: &mut Session,
    graph: &mut Graph,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    recovery::relink(f, graph, shell, checks)?;
    let facts = recovery::hold(f)?;
    let child_pid = facts["pid"].as_i64().ok_or("Held child PID missing")?;
    let start = facts["start"].as_str().ok_or("Held child start missing")?;
    let shell_pid = f.child_pid(f.child_count() - 2); // Shell precedes the return client.
    let held = pinned::Process::pin(u32::try_from(child_pid)?)?;
    recovery::verify_parent(&facts, child_pid, start, shell_pid)?;
    recovery::expire(f, shell, checks, (child_pid, start, held))?;
    recovery::recover(f, graph, shell, checks)?;
    Ok(())
}

#[path = "../../fixture-support/display/pinned.rs"]
mod pinned;
