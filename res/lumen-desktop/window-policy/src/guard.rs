//! Versioned, bounded native guard wire format; no executable payload strings.
use crate::{Result, windows};
use serde_json::Value;
use sha2::{Digest, Sha256};
pub const MAX_BYTES: usize = 32 * 1024;
pub const MAX_TOPOLOGY_BYTES: usize = 1024 * 1024;
pub const MAX_DEPTH: usize = 64;
pub const MAX_ACTIONS: usize = 2048;
const OMIT: &[&str] = &[
    "rect",
    "deco_rect",
    "window_rect",
    "geometry",
    "representation",
    "title",
];
mod canonical;
use canonical::{bounded, canonical, projection, string};
pub fn canonical_topology(tree: &Value) -> Result<Vec<u8>> {
    bounded(tree)?;
    let all = windows(tree);
    if all.len() > 8192
        || all
            .iter()
            .filter(|w| {
                !w.node["app_id"].is_null()
                    || !w.node["window"].is_null()
                    || w.node["shell"] == "xdg_shell"
            })
            .count()
            > 2048
    {
        return Err("Guard topology exceeds node limit".into());
    }
    let mut out = Vec::new();
    canonical(&projection(tree, 0)?, &mut out, 0)?;
    Ok(out)
}
fn witness(node: &Value, out: &mut Vec<u8>) -> Result<()> {
    let id = node["id"]
        .as_u64()
        .filter(|id| *id > 0 && *id <= i64::MAX as u64)
        .ok_or("Invalid guard container")?;
    let pid = node["pid"]
        .as_u64()
        .filter(|pid| *pid >= 2 && *pid <= i32::MAX as u64)
        .ok_or("Invalid guard process")?;
    let foreign = node["foreign_toplevel_identifier"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control))
        .ok_or("Invalid guard surface")?;
    out.extend_from_slice(&id.to_be_bytes());
    out.extend_from_slice(&(pid as u32).to_be_bytes());
    string(foreign, out)
}
fn encode_actions(
    actions: &[Value],
    target: &Value,
    all: &[crate::Window<'_>],
    out: &mut Vec<u8>,
) -> Result<()> {
    let mut unhidden = std::collections::HashSet::new();
    let mut phase = 0;
    for action in actions {
        let id = action["conId"]
            .as_i64()
            .ok_or("Invalid guard action target")?;
        let op = match action["op"].as_str() {
            Some("unhide") if phase == 0 && unhidden.insert(id) => 1,
            Some("show") if phase == 0 && target["id"] == id => {
                phase = 1;
                2
            }
            Some("focus") if phase < 2 && target["id"] == id => {
                phase = 2;
                3
            }
            _ => return Err("Invalid, duplicate or out-of-order guard action".into()),
        };
        out.push(op);
        let node = all
            .iter()
            .find(|w| w.node["id"] == id)
            .ok_or("Guard action disappeared")?;
        witness(node.node, out)?;
    }
    if phase == 1 {
        return Err("Show requires a following focus action".into());
    }
    Ok(())
}
pub fn packet(tree: &Value, source: &Value, target: &Value, actions: &[Value]) -> Result<Vec<u8>> {
    if actions.len() > MAX_ACTIONS {
        return Err("Too many guard actions".into());
    }
    let topology = canonical_topology(tree)?;
    let all = windows(tree);
    let mut out = b"LFG2".to_vec();
    match source["kind"].as_str() {
        Some("none") => out.push(0),
        Some("native") => {
            out.push(1);
            let node = all
                .iter()
                .find(|w| {
                    w.node["id"] == source["conId"]
                        && w.node["foreign_toplevel_identifier"] == source["foreignId"]
                })
                .ok_or("Guard source disappeared")?;
            witness(node.node, &mut out)?;
        }
        _ => return Err("Guard source is unsupported".into()),
    }
    witness(target, &mut out)?;
    out.extend_from_slice(&Sha256::digest(&topology));
    out.extend_from_slice(&(actions.len() as u32).to_be_bytes());
    encode_actions(actions, target, &all, &mut out)?;
    if out.len() > MAX_BYTES {
        return Err("Guard wire exceeds byte limit".into());
    }
    Ok(out)
}
pub fn command(packet: &[u8]) -> Result<String> {
    if packet.len() > MAX_BYTES {
        return Err("Guard wire exceeds byte limit".into());
    }
    Ok(format!(
        "lumen_focus_guard {}",
        packet
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}

#[cfg(test)]
mod tests;
