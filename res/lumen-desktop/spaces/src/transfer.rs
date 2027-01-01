//! Captured desktop transfer. No executable strings cross the native boundary.
use crate::Result;
use lumen_window_policy::guard;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
const MAX_WIRE: usize = 2048;
fn fields(value: &Value, names: &[&str]) -> Result<()> {
    let object = value
        .as_object()
        .ok_or("Expected captured transfer object")?;
    if object.len() != names.len() || names.iter().any(|name| !object.contains_key(*name)) {
        return Err("Unknown or missing captured transfer field".into());
    }
    Ok(())
}
fn id(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .filter(|n| *n > 0 && *n <= 9_007_199_254_740_991)
        .ok_or("Invalid captured native identity".into())
}
fn text(value: &Value, max: usize) -> Result<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= max && !s.chars().any(|c| c.is_control()))
        .ok_or("Invalid captured transfer text".into())
}
fn hex(value: &str, len: usize) -> Result<Vec<u8>> {
    if value.len() != len * 2
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Invalid captured transfer digest".into());
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|p| {
            u8::from_str_radix(std::str::from_utf8(p).map_err(|e| e.to_string())?, 16)
                .map_err(|e| e.to_string())
        })
        .collect()
}
mod topology;
use topology::topology;
mod family;
pub use family::source_family;
mod wire;
pub use wire::{command, packet};
fn walk<'a>(
    node: &'a Value,
    workspace: Option<&'a Value>,
    output: Option<&'a Value>,
    found: &mut Vec<(&'a Value, Option<&'a Value>, Option<&'a Value>)>,
) {
    let workspace = if node["type"] == "workspace" {
        Some(node)
    } else {
        workspace
    };
    let output = if node["type"] == "output" {
        Some(node)
    } else {
        output
    };
    found.push((node, workspace, output));
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            walk(child, workspace, output, found);
        }
    }
}
fn fullscreen_in_path(node: &Value, wanted: &Value, inherited: bool) -> Option<bool> {
    let fullscreen = inherited
        || (matches!(node["type"].as_str(), Some("con" | "floating_con"))
            && node["fullscreen_mode"] != 0);
    if node["id"] == *wanted {
        return Some(fullscreen);
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(found) = fullscreen_in_path(child, wanted, fullscreen) {
                return Some(found);
            }
        }
    }
    None
}
fn contains_fullscreen(node: &Value) -> bool {
    (matches!(node["type"].as_str(), Some("con" | "floating_con")) && node["fullscreen_mode"] != 0)
        || ["nodes", "floating_nodes"].iter().any(|key| {
            node[*key]
                .as_array()
                .into_iter()
                .flatten()
                .any(contains_fullscreen)
        })
}
pub fn snapshot(tree: &Value) -> Result<Value> {
    // The shared traversal validates bytes/nodes/depth before recursive walking.
    let digest = Sha256::digest(topology(tree)?);
    if tree["space_transfer_guard"] != 3
        || tree["window_groups"]["locked"] != false
        || tree["display_spaces"]["available"] != true
    {
        return Err("Captured desktop transfer requires an unlocked supported session".into());
    }
    let session = text(&tree["display_spaces"]["session"], 32)?;
    hex(session, 16)?;
    let generation = text(&tree["display_spaces"]["generation"], 20)?;
    if generation.parse::<u64>().is_err() {
        return Err("Invalid native desktop generation".into());
    }
    Ok(json!({"digest":format!("{digest:x}"),"session":session,"generation":generation}))
}
pub fn source(tree: &Value, wanted: &Value) -> Result<Value> {
    source_family(tree, wanted).map(|(capture, _)| capture)
}
fn managed_role(node: &Value) -> bool {
    node["shell"] == "xdg_shell"
        || (node["shell"] == "xwayland"
            && node["window"]
                .as_u64()
                .is_some_and(|id| id > 0 && id <= u32::MAX.into()))
}
pub fn destination(tree: &Value, desktop: &Value) -> Result<Value> {
    guard::canonical_topology(tree)?;
    let mut all = Vec::new();
    walk(tree, None, None, &mut all);
    let output = all
        .iter()
        .find(|(node, _, _)| node["type"] == "output" && node["name"] == desktop["output"])
        .map(|(node, _, _)| *node)
        .ok_or("Destination display retired")?;
    let live = all
        .iter()
        .find(|(node, _, _)| node["type"] == "workspace" && node["name"] == desktop["name"]);
    if live.is_some_and(|(node, _, owner)| {
        node["id"] != desktop["id"] || owner.is_none_or(|o| o["id"] != output["id"])
    }) {
        return Err("Destination desktop binding changed".into());
    }
    if live.is_none() && !desktop["id"].is_null() {
        return Err("Destination desktop retired".into());
    }
    if live.is_some_and(|(node, _, _)| contains_fullscreen(node)) {
        return Err("A full-screen container retains this destination desktop".into());
    }
    let captured = json!({"logicalId":desktop["logicalId"],"workspace":desktop["id"],"output":output["id"],
            "name":desktop["name"]});
    validate_destination(&captured)?;
    Ok(captured)
}
fn validate_source(source: &Value) -> Result<(u32, [i32; 4])> {
    fields(
        source,
        &["id", "pid", "foreign", "workspace", "output", "rect"],
    )?;
    id(&source["id"])?;
    id(&source["workspace"])?;
    id(&source["output"])?;
    let pid = source["pid"]
        .as_u64()
        .filter(|pid| *pid >= 2 && *pid <= i32::MAX as u64)
        .ok_or("Invalid captured process")?;
    text(&source["foreign"], 256)?;
    let rect = source["rect"]
        .as_array()
        .filter(|r| r.len() == 4)
        .ok_or("Invalid captured placement")?;
    let mut placement = [0; 4];
    for (slot, value) in placement.iter_mut().zip(rect) {
        *slot = value
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or("Invalid captured placement")?;
    }
    if placement[2] <= 0 || placement[3] <= 0 {
        return Err("Invalid captured placement".into());
    }
    Ok((pid as u32, placement))
}
fn validate_destination(destination: &Value) -> Result<()> {
    fields(destination, &["logicalId", "workspace", "output", "name"])?;
    text(&destination["logicalId"], 128)?;
    text(&destination["name"], 512)?;
    id(&destination["output"])?;
    if !destination["workspace"].is_null() {
        id(&destination["workspace"])?;
    }
    Ok(())
}
#[cfg(test)]
mod tests;
