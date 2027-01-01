use super::*;
pub(super) fn start(ctx: &mut Context) -> Result<(Value, Value, Value, usize)> {
    let first = ctx.foot("membership-editor", "first")?;
    let preexisting = ctx.foot("membership-editor", "preexisting")?;
    ctx.checked(&format!("[con_id={}] sticky enable", preexisting["id"]))?;
    let first_before = placement(ctx, &first)?;
    let watch = watcher(ctx, "watch")?;
    Ok((first, preexisting, first_before, watch))
}
pub(super) fn open(ctx: &mut Context, first: &Value) -> Result<()> {
    ctx.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "overview.log", false)?;
    wait("Overview IPC", || Ok(ctx.ipc("status", &[]).ok()))?;
    ui_ipc(ctx, "open", &[&first["id"].to_string()])?;
    wait("application Overview", || Ok(active_ui(ctx)?.then_some(())))?;
    let overview = wait("Overview native window", || {
        Ok(find_node(&ctx.tree()?, |n| n["name"] == "Window Overview"))
    })?;
    ctx.checked(&format!("[con_id={}] focus", overview["id"]))?;
    need(
        ui_ipc(ctx, "prepare", &[])? == "true",
        "Application assignment control not focused",
    )?;
    ctx.key(&["-k", "Return"])?;
    Ok(())
}
pub(super) fn assign_editor(
    ctx: &mut Context,
    first: &Value,
    preexisting: &Value,
    first_before: &Value,
) -> Result<Value> {
    let initial = await_projection(ctx, first, Projection::ACTIVE)?;
    need(
        placement(ctx, first)? == *first_before,
        "Assignment rewrote structural placement",
    )?;
    need(
        native_id(ctx, &first["id"])?["sticky"] == false,
        "Native projection used sticky",
    )?;
    await_projection(ctx, preexisting, Projection::UNSUPPORTED)?;
    need(
        native_id(ctx, &preexisting["id"])?["sticky"] == true,
        "Preexisting sticky was changed",
    )?;
    Ok(initial)
}
pub(super) fn refresh(ctx: &mut Context) -> Result<()> {
    wait("Overview settled", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    ui_ipc(ctx, "refresh", &[])?;
    wait("active membership Overview", || {
        Ok((ctx.ui()?["current"]["allDesktopMembership"]["status"] == "active").then_some(()))
    })?;
    need(
        ctx.ui()?["error"].as_str().unwrap_or("").is_empty(),
        "Overview reported error",
    )?;
    ctx.picture("overview.png")?;
    ui_ipc(ctx, "close", &[])?;
    Ok(())
}
pub(super) fn origin(
    ctx: &mut Context,
    first: &Value,
    first_before: Value,
    initial: Value,
) -> Result<()> {
    ctx.checked("workspace \"2\"; move workspace to output HEADLESS-1")?;
    wait("effective desktop two", || {
        let p = projection(ctx, &first["id"], Projection::ACTIVE)?;
        Ok((p["effective_workspace"]["name"] == "2" && p["projected"] == true).then_some(()))
    })?;
    need(
        placement(ctx, first)? == first_before,
        "Presentation moved structural origin",
    )?;
    need(
        projection(ctx, &first["id"], Projection::ACTIVE)?["origin_workspace"]
            == initial["origin_workspace"],
        "Origin identity changed",
    )?;
    Ok(())
}
pub(super) fn future(ctx: &mut Context) -> Result<(Value, Value, Value)> {
    let third = ctx.foot("membership-editor", "future")?;
    await_projection(ctx, &third, Projection::ACTIVE)?;
    ctx.checked("focus output HEADLESS-2; workspace \"3\"; move workspace to output HEADLESS-2")?;
    let fourth = ctx.foot("membership-editor", "other-output")?;
    let fourth_initial = await_projection(ctx, &fourth, Projection::ACTIVE)?;
    ctx.checked("workspace \"4\"; move workspace to output HEADLESS-2")?;
    wait("second-output effective desktop", || {
        Ok(
            (projection(ctx, &fourth["id"], Projection::ACTIVE)?["effective_workspace"]["name"]
                == "4")
                .then_some(()),
        )
    })?;
    Ok((third, fourth, fourth_initial))
}
pub(super) fn output(
    ctx: &mut Context,
    first: &Value,
    fourth: &Value,
    fourth_initial: Value,
) -> Result<()> {
    need(
        projection(ctx, &first["id"], Projection::ACTIVE)?["effective_workspace"]["name"] == "2",
        "Other output changed first view scope",
    )?;
    need(
        projection(ctx, &fourth["id"], Projection::ACTIVE)?["origin_workspace"]
            == fourth_initial["origin_workspace"],
        "Output-local presentation rewrote origin",
    )?;
    Ok(())
}
