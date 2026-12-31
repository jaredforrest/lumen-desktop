use super::{
    Policy, Result, Value, check_epoch, checked, desktop, endpoint, groups, json,
    policy_path, run, snapshot, transfer, transfer_source, window,
};
pub(super) fn handle(data: &Value) -> Result<Value> {
    if !data.is_object() {
        return Err("Expected an action object".into());
    }
    let epoch = endpoint()?;
    let mut model = Policy::open(policy_path())?;
    let mut state = snapshot(&model, false)?;
    let action = data["action"].as_str().unwrap_or("status");
    if action == "window-groups" {
        return group(data, &epoch, &state);
    }
    let native = state["workspaces"]
        .as_array()
        .cloned()
        .ok_or("Invalid desktop workspaces")?;
    prepare(&mut model, &mut state, &native, &epoch)?;
    match action {
        "transfer" => desktop::transfer(&model, data, &epoch),
        "status" => status(&model, state),
        "desktop-create" | "desktop-reorder" | "desktop-remove" => {
            desktop::edit(&mut model, data, &epoch, action)
        }
        "ordering" => {
            model.configure(
                data["enabled"]
                    .as_bool()
                    .ok_or("Automatic ordering must be boolean")?,
            )?;
            return Ok(json!({"ok":true}));
        }
        "workspace" => desktop::workspace(&model, data, &epoch),
        _ => window::act(&mut model, &state, &native, data, &epoch, action),
    }
}
fn prepare(model: &mut Policy, state: &mut Value, native: &[Value], epoch: &str) -> Result<()> {
    let outputs = run(&["-t", "get_outputs"])?;
    model.reconcile(
        &native,
        outputs.as_array().ok_or("Invalid desktop outputs")?,
    )?;
    let catalog = model.catalog();
    let labels = catalog
        .iter()
        .filter_map(|item| Some((item["name"].as_str()?.to_owned(), item["label"].clone())))
        .collect::<std::collections::HashMap<_, _>>();
    if let Some(rows) = state["windows"].as_array_mut() {
        for window in rows {
            let name = window["workspace"].as_str().unwrap_or("");
            window["workspaceLabel"] = labels.get(name).cloned().unwrap_or_else(|| json!(name));
            window["effectiveWorkspaceLabel"] = window["effectiveWorkspace"]
                .as_str()
                .map(|name| labels.get(name).cloned().unwrap_or_else(|| json!(name)))
                .unwrap_or(Value::Null);
        }
    }
    if let Some(rows) = state["outputs"].as_array_mut() {
        for output in rows {
            output["logicalId"] = model
                .outputs
                .iter()
                .find(|(_, name)| output["name"] == **name)
                .map(|(id, _)| json!(id))
                .unwrap_or(Value::Null);
        }
    }
    state["workspaces"] = json!(catalog);
    state["autoReorder"] = model.state["auto_reorder"].clone();
    state["auto_reorder"] = model.state["auto_reorder"].clone();
    state["assignments"] = model.state["assignments"].clone();
    state["revision"] = model.state["revision"].clone();
    state["sessionEpoch"] = json!(epoch);
    state["capabilities"] = json!({"desktop_lifecycle":true,"desktop_removal":run(&["-t","get_version"])?
                ["desktop_rehome"]==true,"all_desktops":{"supported":true,"scope":"current-display",
                "window_kind":"provider-dependent","native_projection":run(&["-t","get_version"])?
                ["lumen_capabilities"]["all_desktops_projection"]==1}});
    Ok(())
}
fn status(model: &Policy, mut state: Value) -> Result<Value> {
    let tree = run(&["-t", "get_tree"])?;
    state["transferSnapshot"] = transfer::snapshot(&tree).ok().unwrap_or(Value::Null);
    if !state["transferSnapshot"].is_null() {
        if let Some(rows) = state["windows"].as_array_mut() {
            for row in rows {
                let capture = transfer_source(&tree, &row["id"], &model.state["assignments"]);
                match capture {
                    Ok(value) => {
                        row["transfer"] = value;
                        row["transferUnavailable"] = Value::Null;
                    }
                    Err(error) => {
                        row["transfer"] = Value::Null;
                        row["transferUnavailable"] = json!(error);
                    }
                }
            }
        }
        if let Some(desktops) = state["workspaces"].as_array_mut() {
            for desktop in desktops {
                desktop["transfer"] = transfer::destination(&tree, desktop)
                    .ok()
                    .unwrap_or(Value::Null);
            }
        }
    }
    Ok(state)
}
fn group(data: &Value, epoch: &str, state: &Value) -> Result<Value> {
    check_epoch(data, &epoch)?;
    let operation = groups::command(&state["windowGroups"], data)?;
    check_epoch(data, &epoch)?;
    checked(&operation)?;
    return Ok(json!({"ok":true}));
}
