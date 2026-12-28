//! Physical projection gestures retain the original structural ownership.
use super::*;
fn number(node: &Value, section: &str, key: &str) -> Result<i64> {
    node[section][key]
        .as_i64()
        .ok_or("Native gesture geometry unavailable".into())
}
fn origin(f: &Fixture, id: u64) -> Result<Value> {
    let wanted = view(f, id)?["lumen_all_desktops"]["origin_workspace"]["id"]
        .as_str()
        .ok_or("Origin id")?
        .parse::<u64>()?;
    nodes(f)?
        .into_iter()
        .find(|n| n["type"] == "workspace" && n["id"] == wanted)
        .ok_or("Structural origin missing".into())
}
use input::gesture;
fn frame(node: &Value) -> Result<(i64, i64)> {
    Ok((
        number(node, "rect", "x")? + number(node, "rect", "width")? / 2,
        number(node, "rect", "y")? - number(node, "deco_rect", "height")? / 2,
    ))
}
fn raw(f: &Fixture, label: &str, before: &Value) -> Result<()> {
    save(
        &f.options.output.join(format!("{label}-raw.json")),
        &json!({"before":before,"after":f.tree()?}),
    )
}
fn layout_events(path: &std::path::Path) -> Result<Vec<Value>> {
    let bytes = fs::read(path)?;
    require(bytes.len() < 65536, "Gesture event journal bound")?;
    let mut result = Vec::new();
    for line in std::str::from_utf8(&bytes)?.lines() {
        let row: Value = serde_json::from_str(line)?;
        if let Some(payload) = row["payload"].as_str().filter(|p| p.starts_with('{')) {
            let event: Value = serde_json::from_str(payload)?;
            if event["lumen_drag_layout"] == 1 {
                result.push(event);
            }
        }
    }
    Ok(result)
}
pub(super) fn run(f: &mut Fixture, id: u64) -> Result<()> {
    let (log, pointer, node) = tiled::launch(f, id)?;
    tiled_drag(f, id, pointer, &log, &node)?;
    let mut serial = 6;
    let tiled = tiled::resize(f, id, pointer, &log, &mut serial)?;
    tiled::verify_resize(f, id, tiled)?;
    let (original, resized) = floating_drag(f, id, pointer, &log, &mut serial)?;
    edge_gestures(f, id, pointer, &log, &mut serial, &original, &resized)?;
    cross_output(f, id, pointer, &log, &mut serial)?;
    floating_ancestor(f, id, pointer, &log, &mut serial, &original)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":13}),
    )
}
#[path = "projection_drag/edges.rs"]
mod edges;
#[path = "projection_drag/floating.rs"]
mod floating;
#[path = "projection_drag/input.rs"]
mod input;
#[path = "projection_drag/outputs.rs"]
mod outputs;
#[path = "projection_drag/tiled.rs"]
mod tiled;

fn tiled_drag(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    node: &Value,
) -> Result<()> {
    tiled::press_green(f, pointer, log, node)?;

    tiled::verify_fullscreen(f, id, node)?;

    let (x, y, before, layout) = tiled::prepare_drag(f, id)?;

    tiled::drag(f, pointer, log, x, y)?;

    tiled::record(f, id, &before, &layout, log)?;

    tiled::check_layout(f, id, &layout)?;

    Ok(())
}

fn floating_drag(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<(Value, Value)> {
    let original = floating::navigate_origin(f, id)?;

    floating::back_and_forth(f, id, &original)?;

    floating::enable(f, id)?;

    let (floating, moved) = floating::move_window(f, id, pointer, log, serial)?;

    floating::verify_move(f, id, &moved, &floating)?;

    let resized = floating::resize(f, id, pointer, log, serial, &moved)?;

    floating::verify_resize(&resized, &moved)?;

    Ok((original, resized))
}

fn edge_gestures(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
    original: &Value,
    resized: &Value,
) -> Result<()> {
    let (events, subscriber) = edges::journal(f)?;

    let off_events = edges::drag_edge(f, id, pointer, log, serial, resized, &events)?;

    edges::verify_suppressed(f, id, &off_events, resized)?;

    let normal_events = edges::drag_origin(f, id, original, pointer, log, serial, &events)?;

    edges::verify_commit(f, id, &normal_events, subscriber)?;

    Ok(())
}

fn cross_output(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
) -> Result<()> {
    outputs::configure(f, id)?;

    let old = outputs::cross(f, id, pointer, log, serial)?;

    outputs::reject_old(f, &old)?;

    Ok(())
}

fn floating_ancestor(
    f: &mut Fixture,
    id: u64,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
    original: &Value,
) -> Result<()> {
    let ancestor_id = outputs::ancestor(f, id, original)?;

    outputs::project(f, id, ancestor_id)?;

    let (layout, node) = outputs::move_ancestor(f, id, pointer, log, serial)?;

    outputs::verify_move(f, id, &layout)?;

    outputs::resize_ancestor(f, pointer, log, serial, &node)?;

    outputs::verify_resize(f, id, &layout)?;

    Ok(())
}
