use super::{HashSet, Result, Value, display_identity, identity_record, json, text};
mod assign;
type Active<'a> = std::collections::HashMap<String, Vec<&'a Value>>;
const LIMIT: usize = 64;
/// Reconcile one logical member per connected output without moving windows.
pub fn plan(
    mut previous: Vec<Value>,
    desktops: &[Value],
    outputs: &[Value],
    preserve_visible: bool,
    mut new_id: impl FnMut() -> String,
) -> Result<Value> {
    if desktops.len() > LIMIT {
        return Err("The desktop limit is 64".into());
    }
    if outputs.len() > LIMIT || previous.len() > LIMIT {
        return Err("Invalid display context budget".into());
    }
    let mut keys = identities(desktops)?;
    let (output_keys, active) = connected(outputs, desktops)?;
    validate(&previous)?;
    let count = active.values().map(Vec::len).max().unwrap_or(0);
    if count == 0 {
        return disconnected(previous, &keys);
    }
    let mut cohorts: Vec<Value> = previous
        .iter()
        .take(count)
        .map(|cohort| json!({"id":cohort["id"],"members":{}}))
        .collect();
    while cohorts.len() < count {
        let key = new_id();
        if text(&json!(key)).is_none() || cohorts.iter().any(|cohort| cohort["id"] == key) {
            return Err("Invalid generated cohort identity".into());
        }
        cohorts.push(json!({"id":key,"members":{}}));
    }
    assign::existing(
        &mut cohorts,
        &previous,
        &output_keys,
        &active,
        preserve_visible,
    )?;
    let created = assign::missing(
        &mut cohorts,
        &output_keys,
        desktops.len(),
        &mut keys,
        &mut new_id,
    )?;
    assign::retain(&mut cohorts, &previous, &output_keys, desktops);
    Ok(json!({"cohorts":cohorts,"created":created,"provenance":std::mem::take(&mut previous)}))
}
fn identities(desktops: &[Value]) -> Result<HashSet<String>> {
    let mut keys = HashSet::<String>::new();
    for desktop in desktops {
        let key = text(&desktop["logicalId"]).ok_or("Invalid logical desktop identities")?;
        if !desktop.is_object() || !keys.insert(key.to_owned()) {
            return Err("Invalid logical desktop identities".into());
        }
    }
    Ok(keys)
}
fn connected<'a>(outputs: &[Value], desktops: &'a [Value]) -> Result<(Vec<String>, Active<'a>)> {
    let mut output_keys = Vec::<String>::new();
    let mut active = std::collections::HashMap::<String, Vec<&Value>>::new();
    for output in outputs.iter().filter(|output| output["active"] != false) {
        if !output.is_object() {
            return Err("Invalid display list".into());
        }
        let key = display_identity(output)?;
        if active.contains_key(&key) {
            return Err("Ambiguous display identity".into());
        }
        active.insert(
            key.clone(),
            desktops
                .iter()
                .filter(|desktop| desktop["outputId"] == key)
                .collect(),
        );
        output_keys.push(key);
    }
    Ok((output_keys, active))
}
fn validate(previous: &[Value]) -> Result<()> {
    let mut old_ids = HashSet::new();
    for cohort in previous {
        let id = text(&cohort["id"]).ok_or("Invalid cohort identity")?;
        if !old_ids.insert(id.to_owned()) {
            return Err("Invalid cohort identity".into());
        }
        let members = cohort["members"]
            .as_object()
            .ok_or("Invalid cohort members")?;
        if members.len() > LIMIT {
            return Err("Invalid cohort members".into());
        }
        for (output, desktop) in members {
            identity_record(output)?;
            text(desktop).ok_or("Invalid cohort member")?;
        }
    }
    Ok(())
}
fn disconnected(previous: Vec<Value>, keys: &HashSet<String>) -> Result<Value> {
    let cohorts: Vec<Value> = previous
        .iter()
        .filter_map(|cohort| {
            let members = cohort["members"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(_, key)| key.as_str().is_some_and(|key| keys.contains(key)))
                .map(|(output, key)| (output.clone(), key.clone()))
                .collect::<serde_json::Map<String, Value>>();
            (!members.is_empty()).then(|| json!({"id":cohort["id"],"members":members}))
        })
        .collect();
    return Ok(json!({"cohorts":cohorts,"created":[],"provenance":previous}));
}
