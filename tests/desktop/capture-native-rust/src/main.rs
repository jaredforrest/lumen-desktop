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
const MENU_PROBE: &str = r#"
 function captureProbe(){
  function scan(item,name,text){if((name && item.objectName===name) || (text && item.text===text && item.hovered!==undefined && item.visible))return item;for(const child of item.children || []){const found=scan(child,name,text);if(found)return found;}return null;}
  function rect(item,owner){if(!item)return null;const point=item.mapToItem(owner,0,0);return {x:point.x,y:point.y,w:item.width,h:item.height,visible:item.visible,hovered:item.hovered===undefined?false:item.hovered,focused:item.activeFocus};}
  const controls=scan(bar.contentItem,"status-item-controls","");const row=scan(dismiss.contentItem,"","Screen & audio access…");
  return {menu:menu,kind:systemMenu,indicator:rect(captureIndicator,bar.contentItem),controls:rect(controls,bar.contentItem),row:rect(row,dismiss.contentItem),layout:popupLayout(),headings:menuLayoutStatus(),popupFocused:popupContents.activeFocus};
 }
"#;
const SHELL_PROBE: &str = r#"
 IpcHandler {target:"captureAudit"
  function state():string{const bar=root.bars["HEADLESS-1"];return JSON.stringify({ready:!!bar,capture:root.capture.status,lastPublished:root.capture.lastPublished,bar:bar?bar.captureProbe():null});}
 }
"#;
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
    let (client_pid, con_id, pointer, mut checks, row) =
        open_controls(o, &mut f, &mut graph, &accessibility, &shell)?;
    let component = Proxy::new(
        &accessibility,
        row.0.as_str(),
        row.1.as_str(),
        "org.a11y.atspi.Component",
    )?;
    check_routes(
        &mut f,
        &accessibility,
        &shell,
        pointer,
        client_pid,
        con_id,
        &mut checks,
        &component,
    )?;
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

fn open_controls(
    o: &Options,
    f: &mut Session,
    graph: &mut Graph,
    accessibility: &Connection,
    shell: &std::path::Path,
) -> Result<(
    u32,
    u64,
    usize,
    Vec<&'static str>,
    (String, OwnedObjectPath),
)> {
    let pointer = desktop::compositor(o, f)?;
    let (client_pid, con_id) = desktop::launch_client(f, shell)?;
    let mut checks = Vec::new();
    desktop::empty_bar(f, shell, &mut checks)?;
    desktop::link(f, graph, shell, &mut checks)?;
    routing::indicator(
        f,
        accessibility,
        shell,
        pointer,
        client_pid,
        con_id,
        &mut checks,
    )?;
    let row = routing::control_center(f, accessibility, shell, pointer)?;
    Ok((client_pid, con_id, pointer, checks, row))
}

fn check_routes(
    f: &mut Session,
    accessibility: &Connection,
    shell: &std::path::Path,
    pointer: usize,
    client_pid: u32,
    con_id: u64,
    checks: &mut Vec<&'static str>,
    component: &Proxy<'_>,
) -> Result<()> {
    routing::focus(
        f,
        accessibility,
        shell,
        client_pid,
        con_id,
        checks,
        component,
    )?;
    routing::narrow(f, accessibility, shell, pointer, client_pid, con_id, checks)?;
    Ok(())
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
    recovery::verify_parent(&facts, child_pid, start, shell_pid)?;
    recovery::expire(f, shell, checks, child_pid, start)?;
    recovery::recover(f, graph, shell, checks)?;
    Ok(())
}
