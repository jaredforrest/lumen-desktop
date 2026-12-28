use super::*;
pub(super) fn assign_all(ctx: &mut Context, first: &Value) -> Result<Value> {
    assign(ctx, first, "all", None)?;
    wait("all editors sticky", || {
        Ok(sticky(ctx, "membership-editor", 4)?.then_some(()))
    })?;
    let target = ctx.status()?["workspaces"]
        .as_array()
        .ok_or("Missing workspaces")?
        .iter()
        .find(|w| w["name"] == "2")
        .cloned()
        .ok_or("Missing workspace two")?;
    assign(ctx, first, "desktop", Some(target["logicalId"].clone()))?;
    Ok(target)
}
pub(super) fn unstick(
    ctx: &mut Context,
    first: &Value,
    preexisting: &Value,
    target: &Value,
) -> Result<()> {
    wait("first editor unsticky", || {
        Ok((native_id(ctx, &first["id"])?["sticky"] == false).then_some(()))
    })?;
    need(
        native_id(ctx, &preexisting["id"])?["sticky"] == true,
        "Preexisting sticky state changed",
    )?;
    need(
        ctx.status()?["assignments"]["wayland:membership-editor"]
            == json!({"kind":"desktop","target_id":target["logicalId"]}),
        "Desktop assignment changed",
    )?;
    Ok(())
}
pub(super) fn fresh_editor(ctx: &mut Context) -> Result<Value> {
    let fresh = ctx.foot("membership-editor", "desktop-future")?;
    wait("future desktop placement", || {
        Ok((ctx.row(&fresh["id"])?["workspace"] == "2").then_some(()))
    })?;
    Ok(fresh)
}
pub(super) fn tiled(ctx: &mut Context) -> Result<Value> {
    let tiled = ctx.foot("membership-tiled", "tiled")?;
    ctx.checked(&format!("[con_id={}] floating disable", tiled["id"]))?;
    assign(ctx, &tiled, "all", None)?;
    let row = ctx.row(&tiled["id"])?;
    need(
        row["allDesktopMembership"]["status"] == "pending"
            && row["allDesktopMembership"]["reason"]
                .as_str()
                .unwrap_or("")
                .contains("Tiled")
            && native_id(ctx, &tiled["id"])?["sticky"] == false,
        "Tiled state not pending",
    )?;
    Ok(tiled)
}
pub(super) fn pending(ctx: &mut Context, tiled: &Value) -> Result<()> {
    ui_ipc(ctx, "open", &[&tiled["id"].to_string()])?;
    wait("tiled Overview", || {
        let value = ctx.ui()?;
        Ok((active_ui(ctx)? && value["current"]["id"] == tiled["id"]).then_some(()))
    })?;
    need(
        ctx.ui()?["current"]["allDesktopMembership"]["status"] == "pending",
        "Tiled UI status changed",
    )?;
    ctx.picture("pending.png")?;
    ui_ipc(ctx, "close", &[])?;
    Ok(())
}
pub(super) fn fullscreen(ctx: &mut Context, tiled: Value) -> Result<()> {
    ctx.checked(&format!("[con_id={}] floating enable", tiled["id"]))?;
    wait("floating reconciled", || {
        Ok((native_id(ctx, &tiled["id"])?["sticky"] == true).then_some(()))
    })?;
    ctx.checked(&format!("[con_id={}] fullscreen enable", tiled["id"]))?;
    wait("fullscreen pending", || {
        Ok((ctx.row(&tiled["id"])?["allDesktopMembership"]["status"] == "pending").then_some(()))
    })?;
    need(
        native_id(ctx, &tiled["id"])?["fullscreen_mode"] == 1,
        "Fullscreen state changed",
    )?;
    ctx.checked(&format!("[con_id={}] fullscreen disable", tiled["id"]))?;
    wait("fullscreen reconcile", || {
        Ok((native_id(ctx, &tiled["id"])?["sticky"] == true).then_some(()))
    })?;
    Ok(())
}
