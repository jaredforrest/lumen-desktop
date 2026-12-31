use super::{
    Policy, Result, Value, activate_desktop, check_epoch, checked, json, remove, run,
    transfer, transfer_source,
};
pub(super) fn transfer(model: &Policy, data: &Value, epoch: &str) -> Result<Value> {
    validate_request(data)?;
    check_epoch(data, &epoch)?;
    model.require_revision(
        data["revision"]
            .as_i64()
            .ok_or("Invalid desktop revision")?,
    )?;
    let captured = &data["destination"];
    let desktop = model.desktop(
        captured["logicalId"]
            .as_str()
            .ok_or("Invalid destination identity")?,
        true,
    )?;
    let tree = run(&["-t", "get_tree"])?;
    if transfer::destination(&tree, &desktop)? != *captured {
        return Err("The captured destination changed".into());
    }
    let current = transfer_source(&tree, &data["source"]["id"], &model.state["assignments"])?;
    if current != data["source"] {
        return Err("The captured window changed".into());
    }
    let command = transfer::command(&data["snapshot"], &data["source"], captured)?;
    check_epoch(data, &epoch)?;
    checked(&command)?;
    check_epoch(data, &epoch)?;
    return Ok(json!({"ok":true}));
}
pub(super) fn edit(model: &mut Policy, data: &Value, epoch: &str, action: &str) -> Result<Value> {
    let revision = data["revision"]
        .as_i64()
        .ok_or("Invalid desktop revision")?;
    model.require_revision(revision)?;
    check_epoch(data, &epoch)?;
    return match action {
        "desktop-create" => Ok(
            json!({"ok":true,"created":model.create(data["outputId"].as_str().ok_or("Missing output")?,revision)?}),
        ),
        "desktop-reorder" => {
            let order = data["order"]
                .as_array()
                .ok_or("Invalid desktop order")?
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .ok_or("Invalid desktop order".into())
                })
                .collect::<Result<Vec<_>>>()?;
            model.reorder(
                data["outputId"].as_str().ok_or("Missing output")?,
                &order,
                revision,
            )?;
            Ok(json!({"ok":true}))
        }
        _ => remove::remove_desktop(model, data, &epoch),
    };
}
pub(super) fn workspace(model: &Policy, data: &Value, epoch: &str) -> Result<Value> {
    let desktop = if let Some(key) = data["logicalId"].as_str().filter(|v| !v.is_empty()) {
        check_epoch(data, &epoch)?;
        model.desktop(key, true)?
    } else {
        let name = data["workspace"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| data["workspace"].to_string());
        model
            .catalog()
            .into_iter()
            .find(|item| item["name"] == name)
            .ok_or("This workspace no longer exists")?
    };
    activate_desktop(&desktop)?;
    return Ok(json!({"ok":true}));
}
fn validate_request(data: &Value) -> Result<()> {
    if data.as_object().is_none_or(|v| {
        v.len() != 6
            || [
                "action",
                "sessionEpoch",
                "revision",
                "snapshot",
                "source",
                "destination",
            ]
            .iter()
            .any(|k| !v.contains_key(*k))
    }) {
        return Err("Invalid captured desktop transfer request".into());
    }
    Ok(())
}
