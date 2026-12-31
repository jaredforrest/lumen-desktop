//! Exact-instance ownership of native presentation. No structural moves or sticky claims.
use crate::{Policy, Result, process_instance};
use lumen_window_policy::projection::{Projection, parse};
use serde_json::{Value, json};
use std::collections::HashMap;
const LIMIT: usize = 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandOutcome {
    Applied,
    Stale,
    Locked,
}
impl From<()> for CommandOutcome {
    fn from(_: ()) -> Self {
        Self::Applied
    }
}
pub fn checked_reply(code: Option<i32>, stdout: &[u8]) -> Result<CommandOutcome> {
    if stdout.len() > 65536 {
        return Err("Native projection reply exceeds limit".into());
    }
    let reply: Value =
        serde_json::from_slice(stdout).map_err(|_| "Invalid native projection reply")?;
    let row = reply
        .as_array()
        .filter(|rows| rows.len() == 1)
        .and_then(|rows| rows.first())
        .ok_or("Expected one native projection receipt")?;
    if code == Some(0) && row["success"] == true {
        return Ok(CommandOutcome::Applied);
    }
    if code == Some(2)
        && row["success"] == false
        && row["parse_error"] == true
        && row["error"] == "Projection witness unavailable"
    {
        return Ok(CommandOutcome::Stale);
    }
    if code == Some(2)
        && row["success"] == false
        && row["parse_error"] == true
        && row["error"] == "Projection unavailable while session locked"
    {
        return Ok(CommandOutcome::Locked);
    }
    Err("Native projection command failed".into())
}

pub fn uses_native(node: &Value) -> Result<bool> {
    let Some(p) = parse(node)? else {
        return Ok(false);
    };
    if node["shell"] == "xdg_shell" {
        return Ok(true);
    }
    if node["shell"] == "xwayland" && node["window"].as_u64().is_some_and(|id| id > 0) {
        // Only the exact older provider role discriminator selects legacy sticky.
        // Temporary eligibility changes never switch a modern view's backend.
        return Ok(!(node["pid"].as_u64().is_some_and(|pid| pid > 0)
            && !p.enabled
            && !p.supported
            && node["lumen_all_desktops"]["reason"] == "native-view-required"));
    }
    if !p.enabled && !p.supported {
        return Ok(false);
    }
    Err("Unexpected native projection role".into())
}
/// Legacy group ownership cannot use sticky. A verified native projection
/// capability keeps the group intact, including temporarily suspended members.
pub fn grouped_assignment_blocked(node: &Value) -> bool {
    node["_grouped"] == true && !uses_native(node).unwrap_or(false)
}
fn identity(node: &Value, epoch: &str) -> Option<Value> {
    let foreign = node["foreign_toplevel_identifier"].as_str()?;
    if foreign.len() != 32
        || !foreign
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let mut identity = process_instance(node, epoch)?;
    identity["foreign"] = json!(foreign);
    Some(identity)
}
fn request(node: &Value, metadata: &Projection, enabled: bool) -> Result<Option<String>> {
    let Some(origin) = &metadata.origin_workspace else {
        return Ok(None);
    };
    let Some(output) = &metadata.origin_output else {
        return Ok(None);
    };
    let id = node["id"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("Invalid projection window")?;
    let pid = node["pid"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("Invalid projection process")?;
    let foreign = node["foreign_toplevel_identifier"]
        .as_str()
        .filter(|v| {
            v.len() == 32
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or("Invalid projection foreign identity")?;
    Ok(Some(format!(
        "lumen_projection {id} {foreign} {pid} {} {} {} {}",
        origin.id,
        output.id,
        metadata.revision,
        if enabled { "on" } else { "off" }
    )))
}
mod reconcile;
pub use reconcile::reconcile;
pub fn membership(node: &Value) -> Result<Option<Value>> {
    if !uses_native(node)? {
        return Ok(None);
    }
    let Some(p) = parse(node)? else {
        return Ok(None);
    };
    Ok(Some(if !p.supported {
        json!({"status":"pending","reason":"Native presentation is suspended for this window’s current state"})
    } else if p.enabled {
        json!({"status":"active",
                "reason":"Every desktop on this window’s current display; independent visibility masks still apply"})
    } else {
        json!({"status":"pending","reason":"Waiting for checked native presentation"})
    }))
}

#[cfg(test)]
mod tests;
