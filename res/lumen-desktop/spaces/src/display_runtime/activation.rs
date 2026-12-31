use super::{Policy, Result, Value, hex, json};
pub fn activation(
    policy: &Policy,
    desktop: &Value,
    query: &mut impl FnMut(&[&str]) -> Result<Value>,
) -> Result<Option<String>> {
    let tree = query(&["-t", "get_tree"])?;
    let native = &tree["display_spaces"];
    if !native.is_object() {
        return Err("Invalid native display registration".into());
    }
    if native["coupled"] != true {
        return Ok(None);
    }
    if native["available"] != true || policy.state["display_separate"] != false {
        return Err("Display contexts changed; refresh before switching".into());
    }
    let output_id = desktop["outputId"]
        .as_str()
        .ok_or("Invalid desktop output")?;
    let logical_id = desktop["logicalId"]
        .as_str()
        .ok_or("Invalid desktop identity")?;
    let matching: Vec<&Value> = policy.state["display_cohorts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["members"][output_id] == logical_id)
        .collect();
    if matching.len() != 1 {
        return Err("This desktop has no unique display context".into());
    }
    let session = native["session"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Display selection is unavailable")?;
    let generation = native["generation"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Display selection is unavailable")?;
    let cohort = matching[0]["id"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Display selection is unavailable")?;
    let output = desktop["output"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Display selection is unavailable")?;
    let packet = json!({"session":session,"expectedGeneration":generation,"cohort":cohort,"output":output,
        "workspace":desktop["name"],"workspaceId":desktop["id"].as_i64().map(|id|id.to_string())});
    Ok(Some(format!(
        "lumen_window display-spaces activate {}",
        hex(&packet)
    )))
}
