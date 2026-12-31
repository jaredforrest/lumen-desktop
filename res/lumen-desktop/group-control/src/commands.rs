use super::{Native, Result, Value, flag, group_facts, id, json, object, window_mode};
pub(super) fn mode_command(snapshot: &Value, data: &Value) -> Result<String> {
    let fields = object(data)?;
    if fields.len() != 3
        || !fields
            .keys()
            .all(|key| ["epoch", "revision", "windowMode"].contains(&key.as_str()))
    {
        return Err("Invalid captured group presentation request".into());
    }
    if snapshot["available"] != true || snapshot["presentationSupported"] != true {
        return Err("This compositor does not support group window presentation".into());
    }
    if snapshot["locked"] != false {
        return Err("Group window presentation is unavailable while locked".into());
    }
    let epoch = data["epoch"]
        .as_str()
        .filter(|epoch| !epoch.is_empty())
        .ok_or("Missing captured compositor epoch")?;
    if Some(epoch) != snapshot["epoch"].as_str()
        || id(&data["revision"], true)? != id(&snapshot["revision"], true)?
    {
        return Err("The group list or compositor session changed; refresh before acting".into());
    }
    let mode = window_mode(&data["windowMode"])?;
    Ok(format!(
        "lumen_window groups {} mode {mode}",
        snapshot["revision"]
    ))
}

fn captured<'a>(snapshot: &'a Value, data: &Value) -> Result<&'a Value> {
    if data["epoch"] != snapshot["epoch"]
        || id(&data["revision"], true)? != id(&snapshot["revision"], true)?
    {
        return Err("The group list or compositor session changed; refresh before acting".into());
    }
    if !flag(&snapshot["enabled"]) || flag(&snapshot["locked"]) {
        return Err("Window Groups is unavailable".into());
    }
    let workspace = id(&data["workspace"], false)?;
    snapshot["outputs"]
        .as_array()
        .and_then(|outputs| {
            outputs.iter().find(|output| {
                output["name"] == data["output"] && output["workspace"].as_u64() == Some(workspace)
            })
        })
        .filter(|output| !flag(&output["suspended"]))
        .ok_or("The group is no longer on the captured visible desktop".into())
}
pub(super) fn select_command(snapshot: &Value, data: &Value) -> Result<String> {
    let output = captured(snapshot, data)?;
    let gid = id(&data["id"], false)?;
    if !output["groups"]
        .as_array()
        .is_some_and(|groups| groups.iter().any(|group| group["id"].as_u64() == Some(gid)))
    {
        return Err("The group is no longer on the captured visible desktop".into());
    }
    Ok(format!(
        "lumen_window groups {} select-scoped {gid} {} {}",
        snapshot["revision"], output["workspace"], output["name"]
    ))
}
pub(super) fn membership_command(snapshot: &Value, groups: &Value, data: &Value) -> Result<String> {
    let output =
        captured(snapshot, data).map_err(|_| "The captured group list or session changed")?;
    let workspace = id(&data["workspace"], false)?;
    let cid = id(&data["id"], false)?;
    let pid = id(&data["pid"], false)?;
    let source = id(&data["sourceGroup"], false)?;
    let members = groups["groups"]
        .as_array()
        .and_then(|rows| {
            rows.iter().find(|group| {
                group["id"].as_u64() == Some(source)
                    && group["workspace"].as_u64() == Some(workspace)
            })
        })
        .and_then(|group| group["members"].as_array())
        .ok_or("The captured source window or visible desktop changed")?;
    if !members
        .iter()
        .any(|item| item["id"].as_u64() == Some(cid) && item["pid"].as_u64() == Some(pid))
    {
        return Err("The captured source window or visible desktop changed".into());
    }
    let (operation, destination) = destination(data, source, groups, workspace)?;
    let suffix = if operation == "add-scoped" {
        format!(" {source}")
    } else {
        String::new()
    };
    Ok(format!(
        "lumen_window groups {} {operation} {destination} {workspace} {} {cid} {pid}{suffix}",
        snapshot["revision"], output["name"]
    ))
}
fn destination(
    data: &Value,
    source: u64,
    groups: &Value,
    workspace: u64,
) -> Result<(&'static str, u64)> {
    let (operation, destination) = match data["kind"].as_str() {
        Some("new") => ("remove-scoped", source),
        Some("group") => {
            let target = id(&data["groupId"], false)?;
            if target == source
                || !groups["groups"].as_array().is_some_and(|rows| {
                    rows.iter().any(|group| {
                        group["id"].as_u64() == Some(target)
                            && group["workspace"].as_u64() == Some(workspace)
                            && !flag(&group["suspended"])
                    })
                })
            {
                return Err("Choose a different live group on the same desktop".into());
            }
            ("add-scoped", target)
        }
        _ => return Err("Choose an explicit group destination".into()),
    };
    Ok((operation, destination))
}
fn accept(result: &Value) -> Result<()> {
    if !result
        .as_array()
        .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|row| flag(&row["success"])))
    {
        return Err("The compositor rejected the captured group selection".into());
    }
    Ok(())
}
pub(super) fn activate(membership: bool, data: &Value) -> Result<Value> {
    let mut native = Native::open()?;
    let version = native.query(7, "")?;
    if membership && !flag(&version["native_window_group_membership"]) {
        return Err("The compositor cannot safely commit scoped membership intents".into());
    }
    let snapshot = native.group_snapshot()?;
    let command = if membership {
        let groups = group_facts(&native.query(4, "")?["window_groups"])?;
        if groups["revision"] != snapshot["revision"] {
            return Err("The captured group list or session changed".into());
        }
        membership_command(&snapshot, &groups, data)?
    } else {
        select_command(&snapshot, data)?
    };
    native.verify()?;
    accept(&native.query(0, &command)?)?;
    Ok(json!({"ok":true}))
}

pub(super) fn apply_mode(data: &Value) -> Result<Value> {
    let mut native = Native::open()?;
    let snapshot = native.group_snapshot()?;
    let command = mode_command(&snapshot, data)?;
    native.verify()?;
    accept(&native.query(0, &command)?)?;
    native.verify()?;
    Ok(json!({"ok":true,"epoch":snapshot["epoch"],"windowMode":data["windowMode"]}))
}
