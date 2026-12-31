use super::{json, Binding, Value, HashSet, binding, BTreeMap, Map};
fn overlaps(a: &Binding, b: &Binding) -> bool {
    a.mode == b.mode
        && a.physical.key == b.physical.key
        && a.physical.modifiers == b.physical.modifiers
        && a.physical.trigger == b.physical.trigger
        && (a.physical.device == "*"
            || b.physical.device == "*"
            || a.physical.device == b.physical.device)
        && !(a.scope == "application" && b.scope == "application" && a.app != b.app)
}

fn declarations(document: Value) -> Result<Vec<Binding>, String> {
    let object = document
        .as_object()
        .ok_or("Expected shortcut registry version 1 and a bindings list")?;
    if object
        .keys()
        .any(|key| !["version", "bindings"].contains(&key.as_str()))
        || object.get("version").and_then(Value::as_i64) != Some(1)
        || !object.get("version").is_some_and(Value::is_number)
    {
        return Err("Expected shortcut registry version 1 and a bindings list".into());
    }
    let rows = object
        .get("bindings")
        .and_then(Value::as_array)
        .ok_or("Expected shortcut registry version 1 and a bindings list")?;
    if rows.len() > 4096 {
        return Err("Too many shortcut declarations".into());
    }
    let mut values = Vec::new();
    let mut identities = HashSet::new();
    for row in rows {
        let item = binding(row.clone())?;
        if !identities.insert(item.id.clone()) {
            return Err(format!("Duplicate binding ID: {}", item.id));
        }
        values.push(item);
    }
    Ok(values)
}
fn collisions(values: &[Binding]) -> Vec<Value> {
    let mut diagnostics = Vec::new();
    for (index, left) in values.iter().enumerate() {
        if !left.enabled {
            continue;
        }
        for right in values.iter().skip(index + 1) {
            if right.enabled && overlaps(left, right) {
                let chord = left
                    .physical
                    .modifiers
                    .iter()
                    .copied()
                    .chain(std::iter::once(left.physical.key.as_str()))
                    .collect::<Vec<_>>()
                    .join("+");
                diagnostics.push(json!({"code":"shortcut_collision","bindings":[left.id,right.id],
                    "actions":[left.action,right.action],"chord":chord,"trigger":left.physical.trigger,
                    "message":"Overlapping active shortcut scopes; disable or explicitly rescope one declaration."}));
            }
        }
    }
    diagnostics
}
pub(super) fn validate(document: Value) -> Result<Value, String> {
    let values = declarations(document)?;
    let diagnostics = collisions(&values);
    let mut hints: BTreeMap<(String, String, String), Vec<Value>> = BTreeMap::new();
    if diagnostics.is_empty() {
        for item in &values {
            if !item.enabled
                || item.owner == "reserved"
                || item.action == "consumer.binding"
                || item.mode != "default"
                || item.physical.device != "*"
                || item.physical.trigger != "press"
            {
                continue;
            }
            hints
                .entry((item.scope.clone(), item.app.clone(), item.action.clone()))
                .or_default()
                .push(json!({
                "id":item.id,"chord":item.chord,"physical":item.physical.json()}));
        }
    }
    let hints: Vec<_> = hints
        .into_iter()
        .map(|((scope, app, action), mut bindings)| {
            bindings.sort_by_key(|row| {
                (
                    row["physical"]["modifiers"]
                        .as_array()
                        .map(Vec::len)
                        .unwrap_or(0),
                    row["chord"].as_str().unwrap_or("").to_owned(),
                )
            });
            json!({"scope":scope,"appId":app,"action":action,"bindings":bindings})
        })
        .collect();
    let bindings: Vec<_> = values
        .into_iter()
        .map(|item| {
            let mut object = item.raw.as_object().cloned().unwrap_or_else(Map::new);
            object.insert("scope".into(), json!(item.scope));
            object.insert("appId".into(), json!(item.app));
            object.insert("mode".into(), json!(item.mode));
            object.insert("enabled".into(), json!(item.enabled));
            object.insert("physical".into(), item.physical.json());
            Value::Object(object)
        })
        .collect();
    Ok(
        json!({"version":1,"valid":diagnostics.is_empty(),"bindings":bindings,"diagnostics":diagnostics,"hints":hints}),
    )
}
