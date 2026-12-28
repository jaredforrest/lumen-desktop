use super::*;

pub(super) fn create(f: &mut Fixture) -> Result<(Value, Value, Value)> {
    let root = f.mapped(0, 0)?;
    let bystander = f.mapped(1, 0)?;
    ipc!(
        f,
        "[con_id={}] floating disable; [con_id={}] floating disable; [con_id={}] split v",
        i(&root, "id")?,
        i(&bystander, "id")?,
        i(&root, "id")?
    )?;
    let parent = wait("actual single-leaf nonview split", || {
        let parent = native_parent(&f.tree()?, &root["id"]).ok_or("Root parent missing")?;
        Ok((parent["type"] == "con"
            && parent["pid"].is_null()
            && parent["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.len() == 1 && nodes[0]["id"] == root["id"])
            && parent["floating_nodes"]
                .as_array()
                .is_none_or(Vec::is_empty))
        .then_some(parent))
    })?;
    Ok((root, bystander, parent))
}

pub(super) fn move_to_inactive(
    f: &mut Fixture,
    original: &str,
    bystander: &Value,
    parent: &Value,
) -> Result<&'static str> {
    let inactive = "transfer-inactive-split-origin";
    // A nonempty destination keeps the split intact instead of native unwrapping.
    ipc!(
        f,
        "[con_id={}] move container to workspace {inactive}",
        i(bystander, "id")?
    )?;
    ipc!(
        f,
        "[con_id={}] move container to workspace {inactive}",
        i(parent, "id")?
    )?;
    ipc!(
        f,
        "[con_id={}] move container to workspace {original}",
        i(bystander, "id")?
    )?;
    f.focus(1, 0, None)?;
    Ok(inactive)
}

pub(super) fn record(f: &mut Fixture, root: &Value) -> Result<(Value, Value)> {
    let tree = stable(f)?;
    let (workspace, _) = origin(&tree, &root["id"], None, None).ok_or("Inactive origin missing")?;
    let actual_parent = native_parent(&tree, &root["id"]).ok_or("Inactive split missing")?;
    save(
        "inactive-origin-precondition",
        &json!({"tree":tree,"parent":actual_parent,"workspace":workspace}),
    )?;
    Ok((workspace, actual_parent))
}

pub(super) fn verify(
    f: &mut Fixture,
    original: &str,
    root: &Value,
    parent: &Value,
    inactive: &'static str,
    workspace: &Value,
    actual_parent: &Value,
) -> Result<()> {
    require(
        workspace["name"] == inactive
            && actual_parent["id"] == parent["id"]
            && actual_parent["type"] == "con"
            && actual_parent["pid"].is_null()
            && actual_parent["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.len() == 1 && nodes[0]["id"] == root["id"])
            && workspace["nodes"]
                .as_array()
                .is_some_and(|nodes| nodes.len() == 1 && nodes[0]["id"] == parent["id"])
            && workspace["floating_nodes"]
                .as_array()
                .is_none_or(Vec::is_empty)
            && current(f)? == original
            && f.focused(1, 0)?,
        "Fixture must retain an actual inactive origin containing only a nonview split and its last leaf",
    )?;
    Ok(())
}

pub(super) fn retire(
    f: &mut Fixture,
    original: &str,
    root: &Value,
    bystander: &Value,
    parent: &Value,
    inactive: &'static str,
) -> Result<()> {
    move_family(f, original, false, "inactive-origin-last-leaf")?;
    let after = f.tree()?;
    save("inactive-origin-retired", &after)?;
    require(
        find_node(&after, &|node| node["id"] == parent["id"]).is_none()
            && find_node(&after, &|node| {
                node["type"] == "workspace" && node["name"] == inactive
            })
            .is_none(),
        "Empty inactive origin split/workspace did not retire",
    )?;
    ipc!(
        f,
        "[con_id={}] floating enable; [con_id={}] floating enable",
        i(root, "id")?,
        i(bystander, "id")?
    )?;
    Ok(())
}

pub(super) fn query(f: &Fixture, args: &[&str]) -> lumen_spaces::Result<Value> {
    let mut raw_args = vec!["-r"];
    raw_args.extend_from_slice(args);
    let (status, raw) = f.call(&raw_args).map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!(
            "Native initialization query failed: {status}: {raw}"
        ));
    }
    serde_json::from_str(&raw).map_err(|error| error.to_string())
}

pub(super) fn capability(version: &Value, before: &Value) -> Result<()> {
    save(
        "runtime-before-registration",
        &json!({"version":version,"tree":before}),
    )?;
    require(
        version["space_transfer_guard"] == 3 && before["space_transfer_guard"] == 3,
        "Native transfer capability must be advertised before fixture registration",
    )?;
    require(
        before["window_groups"]["locked"] == false,
        "Fixture session must be unlocked",
    )?;
    Ok(())
}
