use super::{
    HashMap, Policy, Result, Value, json, membership, membership_reason, process_instance,
    projection, windows,
};
pub fn reconcile_membership_observed<R: Into<projection::CommandOutcome>>(
    policy: &mut Policy,
    tree: &Value,
    epoch: &str,
    version: &Value,
    command: impl FnMut(&str) -> Result<R>,
) -> Result<Value> {
    let lock = &version["lumen_session_lock"];
    if lock["available"] != true {
        return Err("Native lock observation unavailable".into());
    }
    match lock["locked"].as_bool() {
        Some(false) => reconcile_membership(policy, tree, epoch, command),
        Some(true) => Ok(Value::Object(
            windows(tree)
                .iter()
                .filter_map(|node| {
                    node["id"]
                        .as_u64()
                        .map(|id| (id.to_string(), membership(policy, node, epoch)))
                })
                .collect(),
        )),
        None => Err("Invalid native lock observation".into()),
    }
}
pub fn reconcile_membership<R: Into<projection::CommandOutcome>>(
    policy: &mut Policy,
    tree: &Value,
    epoch: &str,
    mut command: impl FnMut(&str) -> Result<R>,
) -> Result<Value> {
    let before = policy.state["managed_sticky"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut managed = before.clone();
    let observed = windows(tree);
    let live = observed
        .iter()
        .filter_map(|node| node["id"].as_u64().map(|id| (id.to_string(), node)))
        .collect::<HashMap<_, _>>();
    clear(policy, epoch, &mut command, &before, &mut managed, &live)?;
    for node in &observed {
        if projection::uses_native(node)? {
            continue;
        }
        let app = Policy::application(node).unwrap_or_default();
        if policy.state["assignments"][&app]["kind"] != "all" || membership_reason(node).is_some() {
            continue;
        }
        let Some(identity) = process_instance(node, epoch) else {
            continue;
        };
        if node["sticky"] == true {
            continue;
        }
        let key = node["id"]
            .as_u64()
            .ok_or("Invalid window identity")?
            .to_string();
        managed.insert(key.clone(), identity);
        policy.state["managed_sticky"] = json!(managed);
        policy.save()?;
        if command(&format!("[con_id={key}] sticky enable"))?.into()
            != projection::CommandOutcome::Applied
        {
            return Err("Unexpected stale legacy membership result".into());
        }
    }
    if managed != before {
        policy.state["managed_sticky"] = json!(managed);
        policy.save()?;
    }
    projection::reconcile(policy, &observed, epoch, &mut command)?;
    Ok(Value::Object(
        observed
            .iter()
            .filter_map(|node| {
                node["id"]
                    .as_u64()
                    .map(|id| (id.to_string(), membership(policy, node, epoch)))
            })
            .collect(),
    ))
}
type Claims = serde_json::Map<String, Value>;
fn clear<R: Into<projection::CommandOutcome>>(
    policy: &Policy,
    epoch: &str,
    command: &mut impl FnMut(&str) -> Result<R>,
    before: &Claims,
    managed: &mut Claims,
    live: &HashMap<String, &Value>,
) -> Result<()> {
    for (key, record) in before {
        let Some(node) = live.get(key) else {
            managed.remove(key);
            continue;
        };
        if process_instance(node, epoch).as_ref() != Some(record) {
            managed.remove(key);
            continue;
        }
        let app = Policy::application(node).unwrap_or_default();
        if policy.state["assignments"][&app]["kind"] != "all"
            || membership_reason(node).is_some()
            || projection::uses_native(node)?
        {
            if node["sticky"] == true {
                if command(&format!("[con_id={key}] sticky disable"))?.into()
                    != projection::CommandOutcome::Applied
                {
                    return Err("Unexpected stale legacy membership result".into());
                }
            }
            managed.remove(key);
        }
    }
    Ok(())
}
