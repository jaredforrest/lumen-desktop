use super::*;
pub(super) fn nodes<'a>(node: &'a Value, result: &mut Vec<&'a Value>) {
    result.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, result);
            }
        }
    }
}
pub(super) fn sway(args: &[&str], vars: &BTreeMap<String, String>) -> Result<Value> {
    let mut all = vec!["-r"];
    all.extend_from_slice(args);
    json_call("swaymsg", &all, vars)
}
pub(super) fn windows<'a>(tree: &'a Value, app: &str) -> Vec<&'a Value> {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    all.into_iter().filter(|n| n["app_id"] == app).collect()
}
pub(super) fn spaces(
    state: &Path,
    args: &[&str],
    vars: &BTreeMap<String, String>,
) -> Result<Value> {
    let state = path(state);
    let mut all = vec!["--state", state.as_str()];
    all.extend_from_slice(args);
    json_call("lumen-spaces", &all, vars)
}
pub(super) fn desktop_id(status: &Value, name: &str) -> Result<String> {
    status["desktops"]
        .as_object()
        .ok_or("Missing desktops")?
        .iter()
        .find(|(_, value)| value["name"] == name)
        .map(|(id, _)| id.clone())
        .ok_or_else(|| fail(format!("Missing desktop {name}")))
}
pub(super) fn order(status: &Value) -> Result<Vec<String>> {
    Ok(status["order"]
        .as_array()
        .ok_or("Missing order")?
        .iter()
        .take(3)
        .map(|id| {
            status["desktops"][id.as_str().unwrap_or("")]["name"]
                .as_str()
                .unwrap_or("")
                .to_owned()
        })
        .collect())
}
pub(super) fn placed(
    app: &str,
    target: &str,
    count: usize,
    vars: &BTreeMap<String, String>,
) -> Result<bool> {
    let workspaces = sway(&["-t", "get_workspaces"], vars)?;
    let id = workspaces
        .as_array()
        .ok_or("Missing workspaces")?
        .iter()
        .find(|w| w["name"] == target)
        .map(|w| w["id"].clone());
    let Some(id) = id else { return Ok(false) };
    let tree = sway(&["-t", "get_tree"], vars)?;
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let Some(workspace) = all.into_iter().find(|n| n["id"] == id) else {
        return Ok(false);
    };
    Ok(windows(workspace, app).len() == count)
}

pub(super) fn ordering(state: &Path, vars: &Environment) -> Result<()> {
    let before = spaces(state, &["status"], vars)?;
    let identities: BTreeMap<String, String> = ["1", "2", "3"]
        .iter()
        .map(|name| Ok((name.to_string(), desktop_id(&before, name)?)))
        .collect::<Result<_>>()?;
    check(
        order(&before)? == ["3", "2", "1"],
        "Recent desktop order changed",
    )?;
    spaces(state, &["ordering", "false"], vars)?;
    let ordered = spaces(state, &["status"], vars)?;
    check(
        order(&ordered)? == ["1", "2", "3"],
        "Fixed desktop order changed",
    )?;
    check(
        ["1", "2", "3"]
            .iter()
            .all(|name| desktop_id(&ordered, name).ok().as_ref() == identities.get(*name)),
        "Desktop identity changed",
    )?;
    Ok(())
}
