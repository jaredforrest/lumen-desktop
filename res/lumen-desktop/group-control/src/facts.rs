use super::{HashSet, Result, Value, flag, id, json, object, rows, window_mode};
pub(super) fn group_facts(data: &Value) -> Result<Value> {
    let facts = object(data)?;
    if id(&data["version"], false)? != 1
        || !["enabled", "locked", "separate_displays"]
            .iter()
            .all(|key| facts[*key].is_boolean())
        || !flag(&data["separate_displays"])
    {
        return Err("This compositor does not support native window groups".into());
    }
    id(&data["revision"], true)?;
    check_groups(data)?;
    Ok(data.clone())
}
fn check_groups(data: &Value) -> Result<()> {
    let mut groups = HashSet::new();
    let mut members = HashSet::new();
    let mut selected = HashSet::new();
    for group in rows(&data["groups"], 256)? {
        object(group)?;
        let gid = id(&group["id"], false)?;
        let workspace = id(&group["workspace"], false)?;
        id(&group["recent"], true)?;
        if !groups.insert(gid)
            || !group["selected"].is_boolean()
            || !group["suspended"].is_boolean()
            || (flag(&group["selected"]) && !selected.insert(workspace))
        {
            return Err("Invalid native group state".into());
        }
        check_members(group, &mut members)?;
    }
    Ok(())
}
fn check_members(group: &Value, members: &mut HashSet<u64>) -> Result<()> {
    for member in rows(&group["members"], 4096)? {
        object(member)?;
        if !members.insert(id(&member["id"], false)?)
            || id(&member["pid"], false).is_err()
            || !member["group_hidden"].is_boolean()
        {
            return Err("Invalid group membership".into());
        }
    }
    Ok(())
}
pub(super) fn project(
    tree: &Value,
    outputs: &Value,
    workspaces: &Value,
    version: &Value,
    epoch: &str,
) -> Result<Value> {
    if !flag(&version["native_window_group_selector"]) {
        return Err("The compositor does not support visibly scoped group selection".into());
    }
    let groups = group_facts(&tree["window_groups"])?;
    let lock = &version["lumen_session_lock"];
    if object(lock).is_err()
        || id(&lock["version"], false)? != 1
        || !flag(&lock["available"])
        || !lock["locked"].is_boolean()
    {
        return Err("Native session lock facts are unavailable".into());
    }
    let result = visible_groups(outputs, workspaces, &groups)?;
    let focused = rows(outputs, 256)?
        .iter()
        .find(|output| flag(&output["active"]) && flag(&output["focused"]))
        .and_then(|output| output["name"].as_str())
        .unwrap_or("");
    let presentation = flag(&version["native_window_group_presentation"]);
    let mode = if presentation {
        Some(window_mode(&groups["window_mode"])?)
    } else {
        None
    };
    Ok(
        json!({"available":true,"membershipSupported":flag(&version["native_window_group_membership"]),
                "presentationSupported":presentation,"windowMode":mode,"enabled":groups["enabled"],
                "locked":flag(&groups["locked"]) || flag(&lock["locked"]),"epoch":epoch,"revision":groups["revision"],
                "focusedOutput":focused,"outputs":result}),
    )
}

fn visible_groups(outputs: &Value, workspaces: &Value, groups: &Value) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    for output in rows(outputs, 256)? {
        object(output)?;
        if !flag(&output["active"]) {
            continue;
        }
        let name = output["name"]
            .as_str()
            .filter(|name| !name.is_empty() && name.len() <= 256)
            .ok_or("Invalid output identity")?;
        let visible = rows(workspaces, 4096)?
            .iter()
            .filter(|workspace| workspace["output"] == name && flag(&workspace["visible"]))
            .collect::<Vec<_>>();
        if visible.len() != 1 {
            continue;
        }
        let workspace = id(&visible[0]["id"], false)?;
        let mut items = rows(&groups["groups"], 256)?
            .iter()
            .filter(|group| group["workspace"].as_u64() == Some(workspace))
            .collect::<Vec<_>>();
        items.sort_by_key(|group| {
            (
                std::cmp::Reverse(group["recent"].as_u64()),
                group["id"].as_u64(),
            )
        });
        let suspended = items.iter().any(|group| flag(&group["suspended"]));
        let mut summaries = Vec::with_capacity(items.len());
        for group in items {
            let members = rows(&group["members"], 4096)?;
            summaries.push(json!({
                "id":group["id"],"selected":group["selected"],
                "recent":group["recent"],"count":members.len()
            }));
        }
        result.push(
            json!({"name":name,"workspace":workspace,"suspended":suspended,"groups":summaries}),
        );
    }
    Ok(result)
}
