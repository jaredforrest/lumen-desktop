use super::*;

pub(super) fn enable(f: &mut Fixture) -> Result<(Value, Value)> {
    f.ipc("workspace 4")?;
    let tiled = f.map(0, 2)?;
    f.ipc(&format!("[con_id={}] floating disable", i(&tiled, "id")?))?;
    f.map(0, 3)?;
    let groups = f.tree()?["window_groups"].clone();
    f.ipc(&format!("lumen_window groups {} on", groups["revision"]))?;
    let groups = f.tree()?["window_groups"].clone();
    save(
        "projection-group-precondition.json",
        &json!({"groups":groups,"tiled":f.mapped(0,2)?,"peer":f.mapped(0,3)?,"tree":f.tree()?}),
    )?;
    Ok((groups, tiled))
}

pub(super) fn add(f: &mut Fixture, tiled: &Value, groups: &Value) -> Result<u64> {
    let group = groups["groups"]
        .as_array()
        .and_then(|rows| {
            rows.iter().find(|group| {
                group["members"]
                    .as_array()
                    .is_some_and(|members| members.iter().any(|member| member["id"] == tiled["id"]))
            })
        })
        .and_then(|group| group["id"].as_u64())
        .ok_or("Tiled X11 native group missing")?;
    let peer = f.mapped(0, 3)?;
    f.ipc(&format!(
        "lumen_window groups {} add {group} {} {}",
        groups["revision"],
        i(&peer, "id")?,
        i(&peer, "pid")?
    ))?;
    Ok(group)
}

pub(super) fn select(f: &mut Fixture, group: u64) -> Result<()> {
    let groups = f.tree()?["window_groups"].clone();
    f.ipc(&format!(
        "lumen_window groups {} select {group}",
        groups["revision"]
    ))?;
    let groups = f.tree()?["window_groups"].clone();
    f.ipc(&format!(
        "lumen_window groups {} mode one_at_a_time",
        groups["revision"]
    ))?;
    f.focus(0, 3, None)?;
    f.type_only(0, 3, &[(0, 2), (0, 0), (0, 1), (1, 0)])?;
    Ok(())
}

pub(super) fn project(f: &mut Fixture) -> Result<(Value, Value, Value, Value)> {
    let tiled = state(f, 0, 2, Expected::Disabled)?;
    let peer = state(f, 0, 3, Expected::Disabled)?;
    require(
        matches!(tiled["floating"].as_str(), Some("user_off" | "auto_off"))
            && tiled["lumen_state"]["group_hidden"] == true
            && peer["lumen_state"]["group_hidden"] == false,
        "Actual tiled/one-at-a-time precondition missing",
    )?;
    let before_groups = f.tree()?["window_groups"].clone();
    let before = json!([
        identity(&tiled),
        identity(&peer),
        tiled["floating"],
        tiled["lumen_state"],
        peer["lumen_state"]
    ]);
    apply(f, &tiled, true)?;
    apply(f, &peer, true)?;
    Ok((tiled, peer, before_groups, before))
}

pub(super) fn verify(f: &mut Fixture, before_groups: &Value, before: &Value) -> Result<Value> {
    let a = state(f, 0, 2, Expected::Enabled)?;
    let b = state(f, 0, 3, Expected::Enabled)?;
    require(
        f.tree()?["window_groups"] == *before_groups
            && json!([
                identity(&a),
                identity(&b),
                a["floating"],
                a["lumen_state"],
                b["lumen_state"]
            ]) == *before,
        "X11 enable changed group masks, member geometry or tiled structure",
    )?;
    Ok(a)
}

pub(super) fn switch(f: &mut Fixture, a: &Value) -> Result<Value> {
    let origin = metadata(a)?["origin_workspace"].clone();
    f.ipc("workspace 5")?;
    wait("actual grouped X11 effective placement", || {
        let a = state(f, 0, 2, Expected::Enabled)?;
        let b = state(f, 0, 3, Expected::Enabled)?;
        Ok((metadata(&a)?["effective_workspace"]["name"] == "5"
            && metadata(&b)?["effective_workspace"]["name"] == "5")
            .then_some(()))
    })?;
    Ok(origin)
}

pub(super) fn verify_placement(
    f: &mut Fixture,
    tiled: &Value,
    peer: &Value,
    origin: &Value,
) -> Result<()> {
    let a = state(f, 0, 2, Expected::Enabled)?;
    let b = state(f, 0, 3, Expected::Enabled)?;
    require(
        metadata(&a)?["origin_workspace"] == *origin
            && metadata(&b)?["origin_workspace"] == *origin
            && a["lumen_state"]["group_hidden"] == true
            && b["lumen_state"]["group_hidden"] == false
            && identity(&a) == identity(tiled)
            && identity(&b) == identity(peer),
        "Projection changed native group origin, frame or independent one-at-a-time mask",
    )?;
    f.focus(0, 3, None)?;
    require(current(f)? == "5", "Grouped X11 focus jumped origin")?;
    f.type_only(0, 3, &[(0, 2), (0, 0), (0, 1), (1, 0)])?;
    Ok(())
}

pub(super) fn restore(f: &mut Fixture) -> Result<()> {
    let groups = f.tree()?["window_groups"].clone();
    f.ipc(&format!(
        "lumen_window groups {} mode all_together",
        groups["revision"]
    ))?;
    wait("all-together X11 masks", || {
        Ok((f.mapped(0, 2)?["lumen_state"]["group_hidden"] == false
            && f.mapped(0, 3)?["lumen_state"]["group_hidden"] == false)
            .then_some(()))
    })?;
    f.focus(0, 2, None)?;
    require(
        current(f)? == "5",
        "Tiled projected X11 activation jumped origin",
    )?;
    f.type_only(0, 2, &[(0, 3), (0, 0), (0, 1), (1, 0)])?;
    Ok(())
}

pub(super) fn clear(
    f: &mut Fixture,
    tiled: &Value,
    peer: &Value,
    before_groups: &Value,
) -> Result<()> {
    let a = state(f, 0, 2, Expected::Enabled)?;
    let b = state(f, 0, 3, Expected::Enabled)?;
    save(
        "projection-tiled-group.json",
        &json!({"beforeGroups":before_groups,"beforeTiled":tiled,"beforePeer":peer,"afterTiled":a,"afterPeer":b,
                "groups":f.tree()?["window_groups"]}),
    )?;
    apply(f, &a, false)?;
    // Clearing the focused member can change the effective workspace and the
    // remaining member's revision. Each separate actuation owns a fresh witness.
    let remaining = state(f, 0, 3, Expected::Enabled)?;
    save(
        "projection-group-clear-recapture.json",
        &json!({"beforeFirstClear":b,"afterFirstClear":remaining}),
    )?;
    apply(f, &remaining, false)?;
    let groups = f.tree()?["window_groups"].clone();
    f.ipc(&format!("lumen_window groups {} off", groups["revision"]))?;
    f.checks.push("Managed tiled X11 projection retains exact tiled/native group structure and origin; one-at-a-time \
        versus all-together masks remain independent, with real current-desktop key recipients in both modes");
    Ok(())
}
