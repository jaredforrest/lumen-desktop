use super::*;

pub(super) fn save(label: &str, value: &Value) -> Result<()> {
    fs::write(
        Path::new("/artifacts").join(format!("transfer-{label}.json")),
        serde_json::to_vec_pretty(value)?,
    )?;
    Ok(())
}
pub(super) fn stable(f: &Fixture) -> Result<Value> {
    let mut previous = f.tree()?;
    wait("settled native transfer observation", || {
        let tree = f.tree()?;
        let ready = tree == previous;
        previous = tree.clone();
        Ok(ready.then_some(tree))
    })
}
pub(super) fn origin(
    tree: &Value,
    id: &Value,
    workspace: Option<&Value>,
    output: Option<&Value>,
) -> Option<(Value, Value)> {
    let workspace = if tree["type"] == "workspace" {
        Some(tree)
    } else {
        workspace
    };
    let output = if tree["type"] == "output" {
        Some(tree)
    } else {
        output
    };
    if tree["id"] == *id {
        return Some((workspace?.clone(), output?.clone()));
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = tree[key].as_array() {
            for child in children {
                if let Some(found) = origin(child, id, workspace, output) {
                    return Some(found);
                }
            }
        }
    }
    None
}
fn raw_source(tree: &Value, node: &Value) -> Result<Value> {
    let (workspace, output) =
        origin(tree, &node["id"], None, None).ok_or("Missing native origin")?;
    Ok(
        json!({"id":node["id"],"pid":node["pid"],"foreign":node["foreign_toplevel_identifier"],
                "workspace":workspace["id"],"output":output["id"],"rect":[node["rect"]["x"],node["rect"]["y"],
                    node["rect"]["width"],node["rect"]["height"]]}),
    )
}
fn target(f: &Fixture, tree: &Value, name: &str) -> Result<Value> {
    let (status, raw) = f.call(&["-r", "-t", "get_workspaces"])?;
    require(status.success(), "Workspace observation failed")?;
    let rows: Value = serde_json::from_str(&raw)?;
    let live = rows
        .as_array()
        .ok_or("Missing native workspace array")?
        .iter()
        .find(|row| row["name"] == name);
    Ok(policy::destination(
        tree,
        &json!({"logicalId":format!("x11-transfer-{name}"),"name":name,"id":live.map(|row|row["id"].clone()),
                "output":live.map(|row|row["output"].clone()).unwrap_or(json!("HEADLESS-1"))}),
    )?)
}
pub(super) struct Captured {
    pub(super) tree: Value,
    pub(super) snapshot: Value,
    pub(super) command: String,
}
pub(super) fn capture(f: &Fixture, node: &Value, name: &str, forged: bool) -> Result<Captured> {
    let tree = stable(f)?;
    let source = if forged {
        let current = find_node(&tree, &|candidate| candidate["id"] == node["id"])
            .ok_or("Forged-packet source retired before fresh observation")?;
        raw_source(&tree, &current)?
    } else {
        policy::source(&tree, &node["id"])?
    };
    let snapshot = policy::snapshot(&tree)?;
    let command = policy::command(&snapshot, &source, &target(f, &tree, name)?)?;
    Ok(Captured {
        tree,
        snapshot,
        command,
    })
}
pub(super) fn refuse(
    f: &Fixture,
    captured: &Captured,
    label: &str,
    fresh: bool,
    expected_reason: Option<&str>,
) -> Result<()> {
    let before = stable(f)?;
    if fresh {
        require(
            policy::snapshot(&before)? == captured.snapshot,
            "Role-refusal packet must bind the immediately-before native snapshot",
        )?;
    }
    let command = &captured.command;
    let (status, raw) = f.call(&["-r", command])?;
    let reply: Value = serde_json::from_str(&raw)?;
    let after = f.tree()?;
    save(
        label,
        &json!({"command":command,"capturedSnapshot":captured.snapshot,"requiresFreshSnapshot":fresh,
                "expectedReason":expected_reason,"status":status.code(),"reply":reply,"before":before,"after":after}),
    )?;
    require(
        !status.success()
            && reply.as_array().is_some_and(|rows| {
                rows.len() == 1
                    && rows[0]["success"] == false
                    && rows[0]["error"].as_str().is_some_and(|s| {
                        s.starts_with("LST_REJECTED:")
                            && expected_reason.is_none_or(|reason| s.contains(reason))
                    })
            }),
        "Expected exact native transfer refusal",
    )?;
    require(
        before == after,
        "Rejected transfer mutated full native state",
    )
}
pub(super) fn current(f: &Fixture) -> Result<String> {
    let (status, raw) = f.call(&["-r", "-t", "get_workspaces"])?;
    require(status.success(), "Workspace observation failed")?;
    let rows: Value = serde_json::from_str(&raw)?;
    rows.as_array()
        .and_then(|rows| rows.iter().find(|row| row["focused"] == true))
        .and_then(|row| row["name"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| fail("Focused workspace missing"))
}
pub(super) fn identity(node: &Value) -> Value {
    json!({"id":node["id"],"pid":node["pid"],"foreign":node["foreign_toplevel_identifier"],"xid":node["window"],
            "parent":node["lumen_relationships"]["parent"]})
}
pub(super) fn floating(node: &Value) -> Result<bool> {
    match node["floating"].as_str() {
        Some("user_on" | "auto_on") => Ok(true),
        Some("user_off" | "auto_off") => Ok(false),
        _ => Err(fail("Unknown native floating classification")),
    }
}
pub(super) fn outputs(f: &Fixture) -> Result<Value> {
    let (status, raw) = f.call(&["-r", "-t", "get_outputs"])?;
    require(status.success(), "Output observation failed")?;
    Ok(serde_json::from_str(&raw)?)
}
pub(super) fn visible_workspaces(outputs: &Value) -> Result<Value> {
    Ok(Value::Array(
        outputs
            .as_array()
            .ok_or("Native output array missing")?
            .iter()
            .map(|output| {
                json!({"id":output["id"],"name":output["name"],
            "active":output["active"],"current_workspace":output["current_workspace"]})
            })
            .collect(),
    ))
}
