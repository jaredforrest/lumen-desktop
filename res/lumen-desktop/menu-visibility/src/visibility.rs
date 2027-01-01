use super::{BTreeMap, Result, Value};
pub(super) fn snapshot(tree: &Value, outputs: &Value) -> Result<BTreeMap<String, bool>> {
    let outputs = outputs.as_array().ok_or("Invalid compositor snapshot")?;
    if !tree.is_object() {
        return Err("Invalid compositor snapshot".into());
    }
    let active = outputs
        .iter()
        .filter(|row| row["active"] == true)
        .filter_map(|row| {
            Some((
                row["name"].as_str()?.to_owned(),
                row["current_workspace"].as_str().unwrap_or("").to_owned(),
            ))
        })
        .collect::<BTreeMap<_, _>>();
    let mut result = active
        .keys()
        .map(|name| (name.clone(), false))
        .collect::<BTreeMap<_, _>>();
    let mut global = false;
    walk(tree, (None, None), &active, &mut result, &mut global)?;
    if global {
        result.values_mut().for_each(|value| *value = true);
    }
    Ok(result)
}

fn fullscreen_mode(node: &Value) -> Result<i64> {
    let mode = if node.get("fullscreen_mode").is_none() {
        0
    } else {
        node["fullscreen_mode"]
            .as_i64()
            .ok_or("Invalid fullscreen state")?
    };
    if ![0, 1, 2].contains(&mode) {
        return Err("Invalid fullscreen state".into());
    }
    Ok(mode)
}
fn walk(
    node: &Value,
    (output, workspace): (Option<&str>, Option<&str>),
    active: &BTreeMap<String, String>,
    result: &mut BTreeMap<String, bool>,
    global: &mut bool,
) -> Result<()> {
    if !node.is_object() {
        return Err("Invalid compositor node".into());
    }
    let output = if node["type"] == "output" {
        node["name"].as_str()
    } else {
        output
    };
    let workspace = if node["type"] == "workspace" {
        node["name"].as_str()
    } else {
        workspace
    };
    let mode = fullscreen_mode(node)?;
    if node["type"] == "con" || node["type"] == "floating_con" {
        if mode == 2 {
            *global = true;
        }
        if mode == 1 {
            if let Some((name, current)) = output.and_then(|name| active.get_key_value(name)) {
                if workspace == Some(current.as_str()) {
                    result.insert(name.clone(), true);
                }
            }
        }
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                walk(child, (output, workspace), active, result, global)?;
            }
        }
    }
    Ok(())
}
