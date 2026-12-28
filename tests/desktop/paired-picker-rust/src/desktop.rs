use super::*;
pub(super) fn sway(program: &Path, values: &BTreeMap<String, String>, command: &str) -> Result<()> {
    let reply: Value = serde_json::from_str(&call(program, &["-r", command], values)?)?;
    require(
        reply
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
        format!("Sway command rejected: {command}: {reply}"),
    )
}
fn tree(program: &Path, values: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&call(
        program,
        &["-r", "-t", "get_tree"],
        values,
    )?)?)
}
fn find_node(node: &Value, predicate: &impl Fn(&Value) -> bool) -> Option<Value> {
    if predicate(node) {
        return Some(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            if let Some(found) = find_node(child, predicate) {
                return Some(found);
            }
        }
    }
    None
}
pub(super) fn node_by_app(
    program: &Path,
    values: &BTreeMap<String, String>,
    name: &str,
) -> Result<Option<Value>> {
    Ok(find_node(&tree(program, values)?, &|node| {
        node["app_id"] == name
    }))
}
pub(super) fn node_by_id(
    program: &Path,
    values: &BTreeMap<String, String>,
    id: i64,
) -> Result<Option<Value>> {
    Ok(find_node(&tree(program, values)?, &|node| {
        node["id"].as_i64() == Some(id)
    }))
}
pub(super) fn id(node: &Value) -> Result<i64> {
    node["id"]
        .as_i64()
        .ok_or_else(|| fail("Native window ID missing"))
}
fn ipc(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    method: &str,
    args: &[&str],
) -> Result<String> {
    let fixture = fixture.to_str().ok_or("Fixture path invalid")?;
    let mut parts = vec!["-p", fixture, "ipc", "call", "pairTest", method];
    parts.extend_from_slice(args);
    call(qs, &parts, values)
}
pub(super) fn state(qs: &Path, fixture: &Path, values: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&ipc(
        qs,
        fixture,
        values,
        "status",
        &[],
    )?)?)
}
pub(super) fn route(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    id: i64,
    side: &str,
) -> Result<()> {
    ipc(qs, fixture, values, "route", &[&id.to_string(), side])?;
    Ok(())
}
pub(super) fn select(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    id: i64,
) -> Result<()> {
    ipc(qs, fixture, values, "select", &[&id.to_string()])?;
    Ok(())
}
pub(super) fn click(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    label: &str,
) -> Result<()> {
    let value = ipc(qs, fixture, values, "click", &[label])?;
    require(
        value == "true",
        format!(
            "Picker button {label} unavailable: {}",
            state(qs, fixture, values)?
        ),
    )
}
pub(super) fn loaded(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    source: i64,
) -> Result<Option<Value>> {
    let value = state(qs, fixture, values)?;
    Ok((value["source"]["id"].as_i64() == Some(source) && value["busy"] == false).then_some(value))
}
