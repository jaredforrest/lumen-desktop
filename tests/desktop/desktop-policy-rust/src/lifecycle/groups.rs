use super::*;
pub(super) fn open(ctx: &mut Context) -> Result<()> {
    ctx.move_pointer(point(ctx, "window-groups-open", 0.5)?)?;
    ctx.press()?;
    ctx.release()?;
    ctx.picture("groups-open.png")?;
    wait("groups dialog control", || {
        Ok(
            serde_json::from_str::<Value>(&ctx.ipc("geometry", &["window-groups-toggle"])?)?
                .is_object()
                .then_some(()),
        )
    })?;
    wait("groups dialog idle", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    Ok(())
}
pub(super) fn enable(ctx: &mut Context) -> Result<()> {
    ctx.move_pointer(point(ctx, "window-groups-toggle", 0.5)?)?;
    ctx.press()?;
    ctx.release()?;
    wait("groups enabled", || {
        Ok((ctx.status()?["windowGroups"]["enabled"] == true).then_some(()))
    })?;
    wait("groups enabled UI", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    need(
        ctx.ui()?["error"].as_str().unwrap_or("").is_empty(),
        "Group UI error",
    )?;
    ctx.picture("window-groups.png")?;
    Ok(())
}
pub(super) fn select(ctx: &mut Context) -> Result<(Value, i64)> {
    let groups = ctx.status()?["windowGroups"].clone();
    let member = groups["groups"][0]["members"][0].clone();
    need(
        ctx.ipc("selectWindow", &[&member["id"].to_string()])? == "true",
        "Group member not selectable",
    )?;
    let revision = number(&groups["revision"])?;
    Ok((member, revision))
}
pub(super) fn outside(ctx: &mut Context, revision: i64) -> Result<()> {
    let start = point(ctx, "window-group-create", 0.5)?;
    ctx.move_pointer(start)?;
    ctx.press()?;
    ctx.move_pointer((start.0 + 260., start.1 + 70.))?;
    ctx.release()?;
    need(
        ctx.status()?["windowGroups"]["revision"] == revision,
        "Outside group release mutated group",
    )?;
    Ok(())
}
pub(super) fn create(ctx: &mut Context, revision: i64) -> Result<()> {
    ctx.move_pointer(point(ctx, "window-group-create", 0.5)?)?;
    ctx.press()?;
    ctx.release()?;
    wait("group created", || {
        Ok((ctx.status()?["windowGroups"]["revision"]
            .as_i64()
            .unwrap_or(0)
            > revision)
            .then_some(()))
    })?;
    wait("group UI idle", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    Ok(())
}
pub(super) fn verify(ctx: &Context, member: &Value) -> Result<()> {
    let all = ctx.status()?["windowGroups"]["groups"]
        .as_array()
        .ok_or("Missing groups")?
        .clone();
    need(
        all.iter().any(|group| {
            group["members"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|row| row["id"] == member["id"] && row["pid"] == member["pid"])
            })
        }),
        "Group member lost",
    )?;
    Ok(())
}
pub(super) fn disable(ctx: &mut Context) -> Result<()> {
    need(
        ctx.ipc("focusControl", &["window-groups-toggle"])? == "true",
        "Group toggle not focusable",
    )?;
    ctx.key(&["-k", "space"])?;
    wait("groups disabled", || {
        Ok((ctx.status()?["windowGroups"]["enabled"] == false).then_some(()))
    })?;
    wait("group UI idle", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    need(ctx.ui()?["visible"] == true, "Escape closed Overview")?;
    Ok(())
}
