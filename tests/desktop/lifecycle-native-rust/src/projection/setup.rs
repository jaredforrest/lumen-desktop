use super::*;

pub(super) fn launch(f: &mut Fixture) -> Result<(Value, std::path::PathBuf, Vec<Value>, u64)> {
    let invalid = request(
        f,
        "lumen_projection malformed",
        Some("Invalid projection witness"),
    )?;
    let folder = f.options.output.join("owned-client");
    fs::create_dir(&folder)?;
    let client = f.sibling("lifecycle-client")?;
    f.launch(
        &client,
        &[
            folder.to_str().ok_or("Client path")?,
            APP,
            "--projection-input",
        ],
        "client.log",
    )?;
    let owned = wait("native projection views", || {
        let views = nodes(f)?
            .into_iter()
            .filter(|n| n["app_id"] == APP)
            .collect::<Vec<_>>();
        Ok((views.len() == 2).then_some(views))
    })?;
    let id = owned[0]["id"].as_u64().ok_or("Owned ID")?;
    Ok((invalid, folder, owned, id))
}

pub(super) fn settle(f: &mut Fixture, folder: &std::path::Path) -> Result<(Value, Value)> {
    let mut previous = None;
    let origin = wait(
        "owned GTK allocations and stable initial structural layout",
        || {
            let all = nodes(f)?;
            let origin = all
                .iter()
                .find(|n| n["type"] == "workspace" && n["name"] == "1")
                .ok_or("Origin workspace")?;
            let ready = all.iter().filter(|n| n["app_id"] == APP).all(|node| {
                let Some(index) = node["name"]
                    .as_str()
                    .and_then(|name| name.strip_prefix("Lifecycle document "))
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|i| i.checked_sub(1))
                else {
                    return false;
                };
                fs::read(folder.join(format!("allocation-{index}.json")))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .is_some_and(|allocation| {
                        allocation["width"] == node["window_rect"]["width"]
                            && allocation["height"] == node["window_rect"]["height"]
                            && allocation["width"].as_i64().is_some_and(|v| v > 0)
                    })
            });
            let facts = structural(origin);
            let settled = previous.as_ref() == Some(&facts);
            previous = Some(facts);
            save(
                &f.options.output.join("initial-layout-readiness.json"),
                &json!({"allocationReady":ready,"settled":settled,"origin":origin}),
            )?;
            Ok((ready && settled).then_some(origin.clone()))
        },
    )?;
    let before = structural(&origin);
    Ok((origin, before))
}

pub(super) fn enable(f: &mut Fixture, id: u64) -> Result<(Value, Value, Value)> {
    let target = view(f, id)?;
    require(
        target["lumen_all_desktops"]["supported"] == true,
        format!("Projection capability {target}"),
    )?;
    let enable = request(f, &operation(&target, true)?, None)?;
    wait_true("projection enabled", || {
        Ok(view(f, id)?["lumen_all_desktops"]["enabled"] == true)
    })?;
    f.call("swaymsg", &["workspace", "2"])?;
    let projected = wait("native projected view in current Space", || {
        let node = view(f, id)?;
        Ok(
            (node["lumen_all_desktops"]["effective_workspace"]["name"] == "2"
                && node["lumen_all_desktops"]["projected"] == true
                && node["visible"] == true)
                .then_some(node),
        )
    })?;
    Ok((target, enable, projected))
}

pub(super) fn focus_projected(f: &mut Fixture, id: u64) -> Result<Value> {
    f.call("swaymsg", &[&format!("[con_id={id}]"), "focus"])?;
    let workspaces: Value =
        serde_json::from_str(&f.call("swaymsg", &["-t", "get_workspaces", "-r"])?)?;
    require(
        workspaces
            .as_array()
            .ok_or("Workspaces")?
            .iter()
            .any(|w| w["name"] == "2" && w["focused"] == true),
        "Projected native focus jumped to origin",
    )?;
    Ok(workspaces)
}

pub(super) fn verify_structure(
    f: &mut Fixture,
    origin: &Value,
    before: &Value,
    target: &Value,
) -> Result<(Value, Value)> {
    let after_origin = nodes(f)?
        .into_iter()
        .find(|n| n["id"] == origin["id"])
        .ok_or("Retained origin")?;
    save(
        &f.options.output.join("structural-comparison.json"),
        &json!({"before":before,"after":structural(&after_origin),"originBefore":origin,"originAfter":after_origin}),
    )?;
    require(
        structural(&after_origin) == *before,
        "Projection changed structural tile geometry/slot",
    )?;
    let stale = request(
        f,
        &operation(target, false)?,
        Some("Projection witness unavailable"),
    )?;
    Ok((after_origin, stale))
}

pub(super) fn dedicated(
    f: &mut Fixture,
    id: u64,
    owned: &[Value],
    folder: &std::path::Path,
) -> Option<Result<()>> {
    Some(match f.options.scenario.as_str() {
        "projection-lock" => lock::run(f, id, folder),
        "projection-protocol" => protocol::run(f, id),
        "projection-family" => protocol::family(f, id),
        "projection-family-bounds" => protocol::family_bounds(f),
        "projection-drag" => drag::run(f, id),
        "projection-focus" => focus_journey(f, id, owned),
        "projection-clear-readiness" => clear_readiness_probe(f, id, folder),
        _ => return None,
    })
}
