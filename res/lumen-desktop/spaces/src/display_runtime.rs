//! Durable desktop cohorts and captured compositor registration.
use crate::{Policy, Result, display_policy};
use serde_json::{Value, json};
use std::collections::HashMap;

fn active_outputs(outputs: &[Value]) -> Result<Vec<(&Value, String)>> {
    outputs
        .iter()
        .filter(|row| row["active"] != false)
        .map(|row| Ok((row, display_policy::display_identity(row)?)))
        .collect()
}

fn hex(value: &Value) -> String {
    value
        .to_string()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn synchronize(
    policy: &mut Policy,
    query: &mut impl FnMut(&[&str]) -> Result<Value>,
    desired: Option<Value>,
) -> Result<Value> {
    let desired = match desired {
        Some(value) => display_policy::preferences(&value)?,
        None => display_policy::configured()?,
    };
    let outputs = query(&["-t", "get_outputs"])?;
    let outputs = outputs.as_array().ok_or("Invalid connected displays")?;
    let tree = query(&["-t", "get_tree"])?;
    let native = &tree["display_spaces"];
    if native["version"] != 1 || native["session"].as_str().is_none() {
        return Ok(
            json!({"available":false,"separateDisplays":desired["separateDisplays"],"applied":false,
            "primary":null,"error":"Display-space policy requires the updated compositor"}),
        );
    }
    let active = active_outputs(outputs)?;
    let remembered = policy.state["automatic_primary"].as_str();
    let chosen = display_policy::primary(desired["primaryDisplay"].as_str(), remembered, outputs)?;
    let Some(chosen) = chosen else {
        return Ok(
            json!({"available":false,"separateDisplays":desired["separateDisplays"],"applied":false,
            "primary":null,"error":"No connected main display is available"}),
        );
    };
    let chosen_name = chosen["name"].as_str().ok_or("Invalid main display")?;
    let chosen_key = display_policy::display_identity(chosen)?;
    let preferred = desired["primaryDisplay"]
        .as_str()
        .or(remembered)
        .unwrap_or(&chosen_key)
        .to_owned();
    registration::update(policy, &desired, outputs, native)?;
    let cohorts = registration::cohorts(policy, &desired, active.len())?;
    let captured: Vec<Value> = active
        .iter()
        .map(|(row, _)| {
            json!({"id":row["id"].as_u64().map(|id|id.to_string()),
        "name":row["name"],"x":row["rect"]["x"],"y":row["rect"]["y"],
        "width":row["rect"]["width"],"height":row["rect"]["height"]})
        })
        .collect();
    let packet = json!({"version":1,"session":native["session"],"separateDisplays":desired["separateDisplays"],
        "primary":chosen_name,"outputs":captured,"cohorts":cohorts});
    let registration = Registration {
        desired: &desired,
        chosen_name,
        preferred: &preferred,
        chosen_key: &chosen_key,
    };
    register(policy, query, native, registration, packet)
}
struct Registration<'a> {
    desired: &'a Value,
    chosen_name: &'a str,
    preferred: &'a str,
    chosen_key: &'a str,
}
fn register(
    policy: &mut Policy,
    query: &mut impl FnMut(&[&str]) -> Result<Value>,
    native: &Value,
    registration: Registration<'_>,
    packet: Value,
) -> Result<Value> {
    let Registration {
        desired,
        chosen_name,
        preferred,
        chosen_key,
    } = registration;
    if packet.to_string().len() > 65536 {
        return Err("Display contexts exceed the native configuration budget".into());
    }
    if policy.display_packet.as_ref() != Some(&packet)
        || native["available"] != true
        || native["primary"] != chosen_name
        || native["separateDisplays"] != desired["separateDisplays"]
        || policy.display_generation.as_ref() != Some(&native["generation"])
    {
        let mut wire = packet.clone();
        wire["expectedGeneration"] = native["generation"].clone();
        let response = query(&[&format!(
            "lumen_window display-spaces configure {}",
            hex(&wire)
        )])?;
        if !response
            .as_array()
            .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|row| row["success"] == true))
        {
            return Err("Display bindings changed; the captured policy was not applied".into());
        }
        policy.display_packet = Some(packet);
        let refreshed = query(&["-t", "get_tree"])?;
        if !refreshed["display_spaces"].is_object() {
            return Err("Invalid native display registration".into());
        }
        policy.display_generation = Some(refreshed["display_spaces"]["generation"].clone());
        let native = &refreshed["display_spaces"];
        return Ok(status(
            native,
            &desired,
            chosen_name,
            &preferred,
            &chosen_key,
        )?);
    }
    status(native, &desired, chosen_name, &preferred, &chosen_key)
}

fn status(
    native: &Value,
    desired: &Value,
    chosen_name: &str,
    preferred: &str,
    effective: &str,
) -> Result<Value> {
    let available = native["available"] == true;
    let applied = available
        && native["separateDisplays"] == desired["separateDisplays"]
        && native["primary"] == chosen_name;
    let fallback = preferred
        .strip_prefix("connector:")
        .map_or(preferred != effective, |name| name != chosen_name);
    Ok(
        json!({"available":available,"separateDisplays":desired["separateDisplays"],"applied":applied,
        "primary":native["primary"],"primaryIdentity":display_policy::identity_record(preferred)?,
        "fallback":fallback,"coupled":native["coupled"] == true,
        "error":if applied { "" } else { "Display registration was superseded or is unavailable" }}),
    )
}

mod activation;
mod registration;
pub use activation::activation;
#[cfg(test)]
mod tests;
