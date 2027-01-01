use super::{Policy, Result, Value, check_epoch, checked, json, membership_command, run};
pub(super) fn act(
    model: &mut Policy,
    state: &Value,
    native: &[Value],
    data: &Value,
    epoch: &str,
) -> Result<Value> {
    let action = data["action"].as_str().ok_or("Missing window action")?;
    let window = state["windows"]
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|row| row["id"] == data["id"] && row["pid"] == data["pid"])
        })
        .cloned()
        .ok_or("This window is no longer available")?;
    let id = window["id"].as_u64().ok_or("Invalid window identity")?;
    let prefix = format!("[con_id={id}] ");
    if action == "assign" {
        return assign(model, state, data, epoch, &window);
    }
    match action {
        "focus" => checked(&format!(
            "{prefix}{}focus",
            if window["workspace"] == "__i3_scratch" {
                "scratchpad show, "
            } else {
                ""
            }
        ))?,
        "move" => {
            move_to(model, data, epoch, native, &prefix)?;
        }
        "output" => {
            let output = data["output"]
                .as_str()
                .ok_or("Display is no longer connected")?;
            if !state["outputs"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|item| item["name"] == output))
            {
                return Err("Display is no longer connected".into());
            }
            checked(&format!(
                "{prefix}move container to output {}",
                json!(output)
            ))?;
        }
        _ => return Err("Unknown window action".into()),
    }
    Ok(json!({"ok":true}))
}
fn assign(
    model: &mut Policy,
    state: &Value,
    data: &Value,
    epoch: &str,
    window: &Value,
) -> Result<Value> {
    check_epoch(data, &epoch)?;
    let kind = data["kind"]
        .as_str()
        .ok_or("Invalid application assignment")?;
    if kind == "all"
        && state["windows"].as_array().is_some_and(|rows| {
            rows.iter().any(|row| {
                row["application"] == window["application"] && row["assignmentAllBlocked"] == true
            })
        })
    {
        return Err("Turn off window groups before assigning all desktops".into());
    }
    let application = window["application"]
        .as_str()
        .ok_or("An exact typed application identity is required")?;
    model.assign(application, kind, data["target"].as_str())?;
    let tree = run(&["-t", "get_tree"])?;
    lumen_spaces::reconcile_membership_observed(
        model,
        &tree,
        &epoch,
        &run(&["-t", "get_version"])?,
        membership_command,
    )?;
    return Ok(json!({"ok":true}));
}
fn move_to(
    model: &Policy,
    data: &Value,
    epoch: &str,
    native: &[Value],
    prefix: &str,
) -> Result<()> {
    if let Some(key) = data["logicalId"].as_str().filter(|key| !key.is_empty()) {
        check_epoch(data, &epoch)?;
        let desktop = model.desktop(key, true)?;
        checked(&format!(
            "{prefix}move container to workspace {}",
            json!(desktop["name"])
        ))?;
        checked(&format!(
            "{prefix}move workspace to output {}",
            json!(desktop["output"])
        ))?;
    } else {
        let name = data["workspace"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| data["workspace"].to_string());
        if !native.iter().any(|ws| ws["name"] == name) && !(1..10).any(|id| id.to_string() == name)
        {
            return Err("Choose an existing desktop".into());
        }
        checked(&format!(
            "{prefix}move container to workspace {}",
            json!(name)
        ))?;
    }
    Ok(())
}
