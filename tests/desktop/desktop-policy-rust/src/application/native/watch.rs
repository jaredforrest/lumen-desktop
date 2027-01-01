use super::*;
pub(super) fn restart(
    ctx: &mut Context,
    first: &Value,
    watch: usize,
    third: &Value,
    fourth: &Value,
) -> Result<usize> {
    need(
        ctx.children[watch].0.try_wait()?.is_none(),
        "Membership watcher exited during future-instance reconciliation",
    )?;
    ctx.children[watch].stop(libc::SIGTERM)?;
    let restarted_watch = watcher(ctx, "watch-restarted")?;
    assign(ctx, first, "none", None)?;
    for node in [first, third, fourth] {
        await_projection(ctx, node, Projection::OFF)?;
    }
    Ok(restarted_watch)
}
pub(super) fn reset(
    ctx: &mut Context,
    first: &Value,
    preexisting: &Value,
    third: &Value,
    fourth: &Value,
) -> Result<()> {
    need(
        native_id(ctx, &preexisting["id"])?["sticky"] == true,
        "Clear removed preexisting sticky",
    )?;
    assign(ctx, first, "all", None)?;
    for node in [first, third, fourth] {
        await_projection(ctx, node, Projection::ACTIVE)?;
    }
    Ok(())
}
pub(super) fn desktop(ctx: &mut Context, first: &Value) -> Result<Value> {
    let target = ctx.status()?["workspaces"]
        .as_array()
        .ok_or("Missing workspaces")?
        .iter()
        .find(|w| w["name"] == "2")
        .cloned()
        .ok_or("Missing workspace two")?;
    assign(ctx, first, "desktop", Some(target["logicalId"].clone()))?;
    await_projection(ctx, first, Projection::OFF)?;
    let fresh = ctx.foot("membership-editor", "desktop-future")?;
    wait("future explicit desktop", || {
        Ok((ctx.row(&fresh["id"])?["workspace"] == "2").then_some(()))
    })?;
    need(
        ctx.status()?["assignments"]["wayland:membership-editor"]
            == json!({"kind":"desktop","target_id":target["logicalId"]}),
        "Explicit logical target changed",
    )?;
    Ok(fresh)
}
pub(super) fn tiled(ctx: &mut Context) -> Result<Value> {
    let tiled = ctx.foot("membership-tiled", "tiled")?;
    ctx.checked(&format!("[con_id={}] floating disable", tiled["id"]))?;
    let tiled_before = placement(ctx, &tiled)?;
    assign(ctx, &tiled, "all", None)?;
    await_projection(ctx, &tiled, Projection::ACTIVE)?;
    need(
        placement(ctx, &tiled)? == tiled_before,
        "Native tiled assignment converted layout",
    )?;
    need(
        ctx.row(&tiled["id"])?["allDesktopMembership"]["status"] == "active",
        "Tiled native membership not active",
    )?;
    Ok(tiled)
}
pub(super) fn fullscreen(ctx: &mut Context, tiled: &Value) -> Result<()> {
    ctx.checked(&format!("[con_id={}] fullscreen enable", tiled["id"]))?;
    await_projection(ctx, tiled, Projection::PENDING)?;
    need(
        native_id(ctx, &tiled["id"])?["fullscreen_mode"] == 1
            && ctx.row(&tiled["id"])?["allDesktopMembership"]["status"] == "pending",
        "Fullscreen suspension erased native role",
    )?;
    ctx.checked(&format!("[con_id={}] fullscreen disable", tiled["id"]))?;
    await_projection(ctx, tiled, Projection::ACTIVE)?;
    Ok(())
}
