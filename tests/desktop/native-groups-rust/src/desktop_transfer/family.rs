use super::*;

pub(super) fn reparent(ctx: &mut Context, id: &Value) -> Result<(usize, Value)> {
    let client_pid = ctx.captured[1]["pid"].as_u64().ok_or("Owned process PID")?;
    let client = ctx
        .procs
        .iter()
        .position(|p| u64::from(p.0.id()) == client_pid)
        .ok_or("Owned native client absent")?;
    let child_id = ctx.captured[2]["id"].clone();
    // A floating position command selects the output's current workspace.
    // Position first, then establish the explicitly captured family origin.
    ctx.sway(
        &format!("[con_id={child_id}] move position 464 px 316 px; [con_id={child_id}] move container to workspace 2"),
        true)?;
    ctx.write(client, "reparent\n")?;
    wait("ordinary family shares captured origin", || {
        save(
            &ctx.opt.output.join("family-origin-precondition.json"),
            &json!({"child":native_window(ctx,2)?,"location":location(ctx,&child_id)?}),
        )?;
        Ok(
            (native_window(ctx, 2)?["lumen_relationships"]["parent"] == *id
                && location(ctx, &child_id)?["name"] == "2")
                .then_some(()),
        )
    })?;
    Ok((client, child_id))
}

pub(super) fn resize_child(ctx: &mut Context, id: &Value, child_id: &Value) -> Result<()> {
    let (_, _, _, family_old) = capture(ctx, id, "1")?;
    let child_width = native_window(ctx, 2)?["rect"]["width"]
        .as_i64()
        .ok_or("Child width")?;
    ctx.sway(
        &format!(
            "[con_id={child_id}] resize set width {} px",
            child_width + 7
        ),
        true,
    )?;
    wait("descendant frame changes before dispatch", || {
        Ok((native_window(ctx, 2)?["rect"]["width"] != child_width).then_some(()))
    })?;
    command(ctx, &family_old, false, "descendant-frame-stale")?;
    ctx.sway(
        &format!("[con_id={child_id}] resize set width {child_width} px"),
        true,
    )?;
    Ok(())
}

pub(super) fn tile(ctx: &mut Context, id: &Value, child_id: &Value) -> Result<()> {
    ctx.sway(&format!("[con_id={id}] floating disable"), true)?;
    wait("ordinary root becomes tiled", || {
        let node = native_window(ctx, 1)?;
        save(&ctx.opt.output.join("tiled-root-precondition.json"), &node)?;
        Ok(matches!(node["floating"].as_str(), Some("auto_off" | "user_off")).then_some(()))
    })?;
    let root = native_window(ctx, 1)?;
    let x = root["rect"]["x"].as_i64().ok_or("Tiled root x")? + 24;
    let y = root["rect"]["y"].as_i64().ok_or("Tiled root y")? + 36;
    ctx.sway(
        &format!("[con_id={child_id}] move position {x} px {y} px; [con_id={child_id}] move container to workspace 2"),
        true)?;
    Ok(())
}

pub(super) fn move_to(
    ctx: &mut Context,
    target: &str,
    phase: &str,
    id: &Value,
    child_id: &Value,
) -> Result<(Value, Value, Value, Value)> {
    let root_before = frame(ctx, id)?;
    let child_before = frame(ctx, child_id)?;
    let (_, _, _, family_wire) = capture(ctx, id, target)?;
    command(
        ctx,
        &family_wire,
        true,
        &format!("ordinary-{phase}-family-to-{target}"),
    )?;
    wait("entire ordinary family reaches one destination", || {
        Ok(
            (location(ctx, id)?["name"] == target && location(ctx, child_id)?["name"] == target)
                .then_some(()),
        )
    })?;
    let root_after = frame(ctx, id)?;
    let child_after = frame(ctx, child_id)?;
    Ok((root_before, child_before, root_after, child_after))
}

pub(super) fn roles(
    tiled: bool,
    target: &str,
    FamilyChange {
        root_before,
        child_before,
        root_after,
        child_after,
    }: FamilyChange<'_>,
) -> Result<()> {
    ensure(
        (if tiled {
            matches!(
                root_after["floating"].as_str(),
                Some("auto_off" | "user_off")
            )
        } else {
            matches!(root_after["floating"].as_str(), Some("auto_on" | "user_on"))
        }) && root_before["floating"] == root_after["floating"]
            && child_before["floating"] == child_after["floating"],
        "Family transfer converted native tiling/floating roles",
    )?;
    if tiled && target == "3" {
        ensure(
            root_before["rect"]["width"] != root_after["rect"]["width"],
            "Different-width output did not exercise native tiled root layout",
        )?;
    }
    for key in ["width", "height"] {
        ensure(
            (tiled || root_before["rect"][key] == root_after["rect"][key])
                && child_before["rect"][key] == child_after["rect"][key],
            "Family transfer resized a member",
        )?;
    }
    Ok(())
}

pub(super) fn offsets(
    FamilyChange {
        root_before,
        child_before,
        root_after,
        child_after,
    }: FamilyChange<'_>,
) -> Result<()> {
    for key in ["x", "y"] {
        let offset = |root: &Value, child: &Value| -> Result<i64> {
            Ok(child["rect"][key].as_i64().ok_or("Child coordinate")?
                - root["rect"][key].as_i64().ok_or("Root coordinate")?)
        };
        ensure(
            offset(root_before, child_before)? == offset(root_after, child_after)?,
            "Family transfer changed relative offsets",
        )?;
    }
    Ok(())
}

pub(super) fn identity(
    ctx: &mut Context,
    target: &str,
    phase: &str,
    id: &Value,
    FamilyChange {
        root_before,
        child_before,
        root_after,
        child_after,
    }: FamilyChange<'_>,
) -> Result<()> {
    ensure(
        root_before["foreign"] == root_after["foreign"]
            && child_before["foreign"] == child_after["foreign"]
            && root_before["pid"] == root_after["pid"]
            && child_before["pid"] == child_after["pid"]
            && native_window(ctx, 2)?["lumen_relationships"]["parent"] == *id
            && owner(ctx)?["focused"] == true,
        "Family transfer changed ownership, identity or Overview focus",
    )?;
    save(
        &ctx.opt
            .output
            .join(format!("ordinary-{phase}-family-{target}.json")),
        &json!({"rootBefore":root_before,"rootAfter":root_after,"childBefore":child_before,"childAfter":child_after}),
    )?;
    Ok(())
}
