use crate::harness::{
    Fixture, Options, Reference, Result, fail, pause, require, save, wait, wait_true,
};
use serde_json::{Value, json};
use std::fs;
use zbus::blocking::Proxy;
use zbus::zvariant::OwnedValue;

const EXPORTER_NAME: &str = "org.lumen.TestMenuExporter";
const EXPORTER_WINDOW: &str = "Menu Exporter Fixture";

fn state(f: &Fixture) -> Result<Value> {
    f.state()
}
fn selected(f: &Fixture, id: i64) -> Result<bool> {
    Ok(state(f)?["selection"]["id"] == id)
}
fn path(f: &Fixture, ids: &[i32]) -> Result<bool> {
    Ok(state(f)?["exportPath"] == json!(ids))
}
fn events(f: &Fixture) -> Result<Vec<Value>> {
    let data = fs::read_to_string(f.options.output.join("events.jsonl")).unwrap_or_default();
    data.lines()
        .map(|line| serde_json::from_str(line).map_err(Into::into))
        .collect()
}
fn native_node(node: &Value) -> Option<Value> {
    if node["name"] == EXPORTER_WINDOW {
        return Some(node.clone());
    }
    for kind in ["nodes", "floating_nodes"] {
        if let Some(children) = node[kind].as_array() {
            for child in children {
                if let Some(found) = native_node(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}
fn native(f: &Fixture) -> Result<Option<Value>> {
    let tree: Value = serde_json::from_str(&f.call("swaymsg", &["-t", "get_tree"])?)?;
    Ok(native_node(&tree))
}
fn exporter_status(f: &Fixture) -> Result<Value> {
    let control = Proxy::new(&f.session, EXPORTER_NAME, "/Menu", EXPORTER_NAME)?;
    let raw: String = control.call("Status", &())?;
    Ok(serde_json::from_str(&raw)?)
}
fn exporter_call(f: &Fixture, method: &str, kind: Option<&str>) -> Result<()> {
    let control = Proxy::new(&f.session, EXPORTER_NAME, "/Menu", EXPORTER_NAME)?;
    match kind {
        Some(kind) => control.call(method, &(kind,))?,
        None => control.call(method, &())?,
    }
    Ok(())
}
fn globalmenu(f: &Fixture, method: &str, args: &[&str]) -> Result<String> {
    let mut words = vec![
        "-p",
        f.shell.to_str().ok_or("Shell path UTF-8")?,
        "ipc",
        "call",
        "globalmenu",
        method,
    ];
    words.extend_from_slice(args);
    f.call("quickshell", &words)
}
fn exported_open(f: &Fixture) -> Result<()> {
    for _ in 0..4 {
        if state(f)?["exportPath"] == json!([]) {
            break;
        }
        f.key(&["-k", "Escape"])?;
    }
    if state(f)?["menu"] != "" {
        f.key(&["-k", "Escape"])?;
    }
    f.call("swaymsg", &["[title=\"Menu Exporter Fixture\"]", "focus"])?;
    wait_true("captured exporter focus", || {
        let status = exporter_status(f)?;
        let state = state(f)?;
        Ok(state["bridge"]["supported"] == true
            && state["bridge"]["revision"] == status["revision"])
    })?;
    globalmenu(f, "open", &["10"])?;
    wait_true("exported File root", || path(f, &[10]))
}
fn heading(f: &Fixture, id: i32) -> Result<()> {
    f.key(&["-k", "Right"])?;
    wait_true(&format!("keyboard reaches heading {id}"), || path(f, &[id]))
}
fn action(f: &Fixture, reference: &Reference) -> Result<bool> {
    f.action(reference)
}
fn checked_state(f: &Fixture, reference: &Reference) -> Result<bool> {
    let item = Proxy::new(
        &f.a11y,
        reference.0.as_str(),
        reference.1.as_str(),
        "org.a11y.atspi.Accessible",
    )?;
    let states: Vec<u32> = item.call("GetState", &())?;
    Ok(states.first().is_some_and(|word| word & (1 << 4) != 0))
}
fn description(f: &Fixture, reference: &Reference) -> Result<String> {
    let properties = Proxy::new(
        &f.a11y,
        reference.0.as_str(),
        reference.1.as_str(),
        "org.freedesktop.DBus.Properties",
    )?;
    let value: OwnedValue =
        properties.call("Get", &("org.a11y.atspi.Accessible", "Description"))?;
    Ok(String::try_from(value)?)
}
fn same_identity(f: &Fixture, pid: u32) -> Result<Value> {
    let node = wait("actual exporter window", || native(f))?;
    let status = exporter_status(f)?;
    require(
        node["pid"] == pid && status["pid"] == pid && node["window"] == status["xid"],
        format!("Exporter PID/XID mismatch: {node} {status}"),
    )?;
    Ok(node)
}
fn clean_shell(f: &Fixture) -> Result<()> {
    let log = fs::read_to_string(f.options.output.join("shell.log"))?;
    for error in [
        "TypeError:",
        "ReferenceError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
    ] {
        require(!log.contains(error), format!("Shell error {error}: {log}"))?;
    }
    Ok(())
}

mod activation;
mod heading;
mod overflow;
mod paint;
mod pointer;
mod replacement;
mod setup;
use paint::{hovered, painted_cards};
pub fn run(options: Options) -> Result<(Vec<&'static str>, Value)> {
    let mut f = Fixture::new(options)?;
    let builtin_text = setup::built_in(&mut f)?;
    let mut checks = vec![
        "Production built-in menu text scales to 150 percent with painted row width",
        "Actual owned Desktop/Application/Window heading traversal with arrows and Escape",
    ];

    let (exporter, identity) = setup::start(&mut f)?;
    checks.push("Actual same-PID private XWayland window, registrar identity and dynamic DBusMenu transport");
    heading::run(&mut f, &mut checks)?;
    overflow::run(&mut f, &mut checks)?;
    pointer::run(&mut f, &mut checks)?;
    activation::run(&mut f, &mut checks)?;
    let replacement = replacement::finish(&mut f, &mut checks, exporter)?;
    clean_shell(&f)?;
    Ok((
        checks,
        json!({"source":"Installed shell and real private same-PID DBusMenu XWayland exporter; no unexported app \
            parity claim", "textScale":1.5,"builtinText":builtin_text,"initialExporter":{"pid":identity["pid"],
            "xid":identity["window"]}, "replacementExporter": replacement}),
    ))
}
