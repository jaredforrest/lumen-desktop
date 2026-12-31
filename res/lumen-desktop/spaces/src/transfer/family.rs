use super::{
    Result, Value, fullscreen_in_path, json, managed_role, topology, validate_source, walk,
};
pub fn source_family(tree: &Value, wanted: &Value) -> Result<(Value, Vec<Value>)> {
    topology(tree)?;
    let mut all = Vec::new();
    walk(tree, None, None, &mut all);
    let (node, workspace, output) = all
        .iter()
        .copied()
        .find(|(node, _, _)| node["id"] == *wanted)
        .ok_or("Captured window retired")?;
    let workspace = workspace.ok_or("Window has no ordinary desktop")?;
    let output = output.ok_or("Window has no output")?;
    validate_root(tree, node, workspace, wanted)?;
    let rectangle = ["x", "y", "width", "height"].map(|key| node["rect"][key].clone());
    let captured = json!({"id":node["id"],"pid":node["pid"],"foreign":node["foreign_toplevel_identifier"],
            "workspace":workspace["id"],"output":output["id"],"rect":rectangle});
    validate_source(&captured)?;
    let mut family = vec![(node, 0usize)];
    let mut next = 0;
    while next < family.len() {
        let (parent, depth) = family[next];
        for (child, child_workspace, child_output) in &all {
            if !related(child, parent)? {
                continue;
            }
            if family.len() >= 16
                || depth >= 15
                || family.iter().any(|(member, _)| member["id"] == child["id"])
            {
                return Err("Window family exceeds the captured transfer bound".into());
            }
            validate_child(
                tree,
                child,
                *child_workspace,
                *child_output,
                workspace,
                output,
            )?;
            family.push((child, depth + 1));
        }
        next += 1;
    }
    Ok((
        captured,
        family
            .into_iter()
            .map(|(member, _)| member.clone())
            .collect(),
    ))
}
fn related(child: &Value, parent: &Value) -> Result<bool> {
    let validated_parent = child["lumen_relationships"]["parent"] == parent["id"];
    // An unsupported X11 edge cannot authorize membership. Its raw XID
    // observation can only refuse an otherwise misleading transfer offer.
    let unsupported_x11_edge = child["shell"] == "xwayland"
        && parent["shell"] == "xwayland"
        && parent["window"]
            .as_u64()
            .is_some_and(|id| id > 0 && id <= u32::MAX.into())
        && child["lumen_relationships"]["parent_supported"] != true
        && child["window_properties"]["transient_for"] == parent["window"];
    if unsupported_x11_edge {
        return Err("An unsupported owned window retains this desktop".into());
    }
    Ok(validated_parent)
}
fn validate_root(tree: &Value, node: &Value, workspace: &Value, wanted: &Value) -> Result<()> {
    let relation = &node["lumen_relationships"];
    let state = &node["lumen_state"];
    if lumen_window_policy::projection::parse(node)?.is_some_and(|p| p.enabled) {
        return Err("Clear all-desktop presentation before moving this window".into());
    }
    if !managed_role(node)
        || node["sticky"] != false
        || node["fullscreen_mode"] != 0
        || fullscreen_in_path(tree, wanted, false) != Some(false)
        || workspace["name"] == "__i3_scratch"
        || relation["parent_supported"] != true
        || !relation["parent"].is_null()
        || modal(relation)
        || restricted(node, state)
    {
        return Err(
            "This window retains its current desktop while owned, group-hidden, hidden, filled, paired or full screen"
                .into());
    }
    Ok(())
}
fn modal(relation: &Value) -> bool {
    relation["version"] != 1
        || !(relation["modal"].is_null() || relation["modal"].is_boolean())
        || relation["modal"] == true
}
fn restricted(node: &Value, state: &Value) -> bool {
    state["group_hidden"] != false
        || !node["lumen_pair"]["id"].is_null()
        || node["lumen_pair"]["survivor"] == true
        || state["pair_owned"] != false
        || state["hidden"] != false
        || state["minimised"] != false
        || state["filled"] != false
        || state["desktop_hidden"] != false
        || !state["restore_workspace"].is_null()
}
fn validate_child(
    tree: &Value,
    child: &Value,
    child_workspace: Option<&Value>,
    child_output: Option<&Value>,
    workspace: &Value,
    output: &Value,
) -> Result<()> {
    let relation = &child["lumen_relationships"];
    let state = &child["lumen_state"];
    if lumen_window_policy::projection::parse(child)?.is_some_and(|p| p.enabled) {
        return Err(
            "Clear all-desktop presentation for every window in this family before moving it"
                .into(),
        );
    }
    if !matches!(child["floating"].as_str(), Some("user_on" | "auto_on"))
        || child_workspace.is_none_or(|owner| owner["id"] != workspace["id"])
        || child_output.is_none_or(|owner| owner["id"] != output["id"])
        || !managed_role(child)
        || child["sticky"] != false
        || child["fullscreen_mode"] != 0
        || fullscreen_in_path(tree, &child["id"], false) != Some(false)
        || relation["parent_supported"] != true
        || modal(relation)
        || restricted(child, state)
    {
        return Err("This window family retains its desktop while a member is modal, tiled, hidden, saved or paired"
                .into());
    }
    let child_capture = json!({"id":child["id"],"pid":child["pid"],"foreign":child["foreign_toplevel_identifier"],
            "workspace":workspace["id"],"output":output["id"],"rect":[child["rect"]["x"],child["rect"]["y"],
                child["rect"]["width"],child["rect"]["height"]]});
    validate_source(&child_capture)?;
    Ok(())
}
