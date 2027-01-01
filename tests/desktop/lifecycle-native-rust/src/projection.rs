//! Native projection keeps the original scene/container and structural slot.
use crate::harness::{Fixture, Options, Result, require, save, wait, wait_true};
use serde_json::{Value, json};
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
#[path = "projection_drag.rs"]
mod drag;
#[path = "projection_lock.rs"]
mod lock;
#[path = "projection_protocol.rs"]
mod protocol;
const APP: &str = "org.example.MruA";
static ACTION: AtomicUsize = AtomicUsize::new(0);
fn nodes(f: &Fixture) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    Ok(all)
}
fn view(f: &Fixture, id: u64) -> Result<Value> {
    nodes(f)?
        .into_iter()
        .find(|n| n["id"] == id)
        .ok_or("Owned view missing".into())
}
fn request(f: &Fixture, operation: &str, expected_error: Option<&str>) -> Result<Value> {
    let before = f.tree()?;
    let result = Command::new("swaymsg")
        .args(["-r", operation])
        .env_clear()
        .envs(&f.vars)
        .output()?;
    save(
        &f.options.output.join(format!(
            "action-{:03}.json",
            ACTION.fetch_add(1, Ordering::Relaxed)
        )),
        &json!({"operation":operation,"before":before,"stdout":String::from_utf8_lossy(&result.stdout),
                "stderr":String::from_utf8_lossy(&result.stderr),"exit":result.status.code(),"after":f.tree()?}),
    )?;
    let value: Value = serde_json::from_slice(&result.stdout)?;
    let rows = value
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("One native receipt required")?;
    if let Some(error) = expected_error {
        require(
            result.status.code() == Some(2)
                && rows[0]["success"] == false
                && rows[0]["parse_error"] == true
                && rows[0]["error"] == error,
            format!("Wrong native refusal: {:?} {value}", result.status),
        )?;
    } else {
        require(
            result.status.success() && rows[0]["success"] == true,
            format!("Native projection failed: {:?} {value}", result.status),
        )?;
    }
    Ok(value)
}
fn operation(node: &Value, enabled: bool) -> Result<String> {
    let p = &node["lumen_all_desktops"];
    Ok(format!(
        "lumen_projection {} {} {} {} {} {} {}",
        node["id"].as_u64().ok_or("ID")?,
        node["foreign_toplevel_identifier"]
            .as_str()
            .ok_or("Foreign")?,
        node["pid"].as_u64().ok_or("PID")?,
        p["origin_workspace"]["id"].as_str().ok_or("Origin")?,
        p["origin_output"]["id"].as_str().ok_or("Output")?,
        p["revision"].as_str().ok_or("Revision")?,
        if enabled { "on" } else { "off" }
    ))
}
fn structural(node: &Value) -> Value {
    json!({"id":node["id"],"type":node["type"],"layout":node["layout"],"rect":node["rect"],"percent":node["percent"],
            "floating":node["floating"],
        "nodes":node["nodes"].as_array().map(|a|a.iter().map(structural).collect::<Vec<_>>()),
            "floating_nodes":node["floating_nodes"].as_array().map(|a|a.iter().map(structural).collect::<Vec<_>>())})
}
pub fn run(options: Options) -> Result<()> {
    let full = options.scenario == "projection";
    let interaction = options.scenario == "projection-interaction";
    let mut f = Fixture::new(options)?;
    let (invalid, folder, owned, id) = setup::launch(&mut f)?;
    let (origin, before) = setup::settle(&mut f, &folder)?;
    let (target, enable, projected) = setup::enable(&mut f, id)?;
    let workspaces = setup::focus_projected(&mut f, id)?;
    let (after_origin, stale) = setup::verify_structure(&mut f, &origin, &before, &target)?;
    if let Some(result) = setup::dedicated(&mut f, id, &owned, &folder) {
        return result;
    }
    if full {
        journey(&mut f, id, &owned, &before, &origin)?;
    }
    if interaction {
        interaction_journey(&mut f, id, &owned, &folder)?;
    }
    let clear = clear_journey(&mut f, id, &folder)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":7,"invalidHandler":invalid,"enable":enable,
            "projected":projected,"workspaces":workspaces,"structuralBefore":before,
            "structuralAfter":structural(&after_origin),"stale":stale,"clear":clear,
            "scope":"Native structural projection, exact witnesses, foreground clear origin continuity \
                with real GTK input and independent background clear without focus theft"}),
    )?;
    Ok(())
}
use controls::{audit, click, clicks, switch_restore, switch_to};
use pause::OwnedPause;
use pointer::{pointer_matches, pointer_witness, require_press_at, wait_pointer_witness};
use scenarios::clear_journey;
use scenarios::clear_readiness_probe;
use scenarios::focus_journey;
use scenarios::interaction_journey;
use scenarios::journey;
use workspace::{current_workspace, focused, group, guard_rejected};
mod clear;
mod clicks;
mod desktop;
mod focus;
mod groups;
mod pair;
mod pause;
mod pointer;
mod readiness;
mod revision;
mod setup;
mod stacking;

fn exercise_desktop(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    desktop::launch_shell(f, id, ordinary)?;

    let origin_before_desktop = desktop::show(f, id)?;

    desktop::verify_hidden(f, id, ordinary)?;

    desktop::restore(f, id, &origin_before_desktop)?;

    desktop::minimize(f, id, ordinary)?;

    desktop::fullscreen(f, id, ordinary)?;

    desktop::unhide(f, id, ordinary)?;

    desktop::switch_fullscreen(f, id, ordinary)?;

    desktop::restore_fullscreen(f, id, ordinary)?;

    Ok(())
}
mod controls;
mod scenarios;
mod workspace;

struct PointerDriver<'a> {
    log: &'a std::path::Path,
    pointer: usize,
}
struct ClickTarget<'a> {
    folder: &'a std::path::Path,
    expected: usize,
    id: u64,
    label: &'a str,
}
struct Target {
    target_pid: u64,
    pid: u32,
    id: u64,
}
struct Press {
    x: i64,
    y: i64,
    count: usize,
}
