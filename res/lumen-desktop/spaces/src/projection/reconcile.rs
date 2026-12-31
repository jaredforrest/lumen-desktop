use super::{
    CommandOutcome, HashMap, LIMIT, Policy, Result, Value, identity, json, parse, request,
    uses_native,
};
pub fn reconcile<R: Into<CommandOutcome>>(
    policy: &mut Policy,
    observed: &[Value],
    epoch: &str,
    command: &mut impl FnMut(&str) -> Result<R>,
) -> Result<()> {
    let existing = policy.state["managed_projection"].as_object();
    if existing.is_some_and(|map| map.len() > LIMIT) || observed.len() > LIMIT {
        return Err("Native projection inventory exceeds limit".into());
    }
    let before = existing.cloned().unwrap_or_default();
    let mut managed = before.clone();
    let live: HashMap<_, _> = observed
        .iter()
        .filter_map(|node| node["id"].as_u64().map(|id| (id.to_string(), node)))
        .collect();
    clear(policy, &before, &mut managed, &live, epoch, command)?;
    apply(policy, observed, &mut managed, epoch, command)?;
    if managed != before {
        policy.state["managed_projection"] = json!(managed);
        policy.save()?;
    }
    Ok(())
}
type Claims = serde_json::Map<String, Value>;
fn clear<R: Into<CommandOutcome>>(
    policy: &Policy,
    before: &Claims,
    managed: &mut Claims,
    live: &HashMap<String, &Value>,
    epoch: &str,
    command: &mut impl FnMut(&str) -> Result<R>,
) -> Result<()> {
    for (key, record) in before {
        let Some(node) = live.get(key) else {
            managed.remove(key);
            continue;
        };
        if identity(node, epoch).as_ref() != Some(record) {
            managed.remove(key);
            continue;
        }
        let Some(metadata) = parse(node)? else {
            continue;
        };
        let app = Policy::application(node).unwrap_or_default();
        if policy.state["assignments"][&app]["kind"] != "all" {
            if metadata.enabled {
                // A hidden native scratchpad view has no structural origin. Retain
                // the exact ownership record until restoration permits checked clear.
                let Some(operation) = request(node, &metadata, false)? else {
                    continue;
                };
                if command(&operation)?.into() != CommandOutcome::Applied {
                    continue;
                }
            }
            managed.remove(key);
        } else if !metadata.enabled && !metadata.supported {
            // Keep ownership through native suspension; never move/ungroup/restore.
        }
    }
    Ok(())
}
fn apply<R: Into<CommandOutcome>>(
    policy: &mut Policy,
    observed: &[Value],
    managed: &mut Claims,
    epoch: &str,
    command: &mut impl FnMut(&str) -> Result<R>,
) -> Result<()> {
    for node in observed {
        if !uses_native(node)? {
            continue;
        }
        let app = Policy::application(node).unwrap_or_default();
        if policy.state["assignments"][&app]["kind"] != "all" {
            continue;
        }
        let Some(metadata) = parse(node)? else {
            continue;
        };
        // A provider-validated bounded nonmodal family may stage each member's
        // own direct flag. This exact reason grants no inherited assignment.
        let direct_family_intent = node["lumen_all_desktops"]["reason"] == "owned-family-pending";
        if metadata.enabled || (!metadata.supported && !direct_family_intent) {
            continue;
        }
        let Some(record) = identity(node, epoch) else {
            continue;
        };
        let Some(operation) = request(node, &metadata, true)? else {
            continue;
        };
        let key = node["id"]
            .as_u64()
            .ok_or("Invalid projection window")?
            .to_string();
        managed.insert(key, record);
        policy.state["managed_projection"] = json!(managed);
        policy.save()?; // durable claim precedes actuation, actual metadata confirms success
        let _outcome: CommandOutcome = command(&operation)?.into();
    }
    Ok(())
}
