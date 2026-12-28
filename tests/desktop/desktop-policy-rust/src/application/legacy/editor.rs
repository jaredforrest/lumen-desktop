use super::*;
pub(super) fn start(ctx: &mut Context) -> Result<(Value, Value, usize)> {
    let first = ctx.foot("membership-editor", "first")?;
    let preexisting = ctx.foot("membership-editor", "preexisting")?;
    ctx.checked(&format!("[con_id={}] sticky enable", preexisting["id"]))?;
    let watch = watcher(ctx, "watch")?;
    ctx.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "overview.log", false)?;
    wait("Overview IPC", || Ok(ctx.ipc("status", &[]).ok()))?;
    ui_ipc(ctx, "open", &[&first["id"].to_string()])?;
    wait("application Overview", || Ok(active_ui(ctx)?.then_some(())))?;
    Ok((first, preexisting, watch))
}
pub(super) fn focus(ctx: &mut Context) -> Result<()> {
    let overview = wait("Overview native window", || {
        Ok(find_node(&ctx.tree()?, |n| n["name"] == "Window Overview"))
    })?;
    ctx.checked(&format!("[con_id={}] focus", overview["id"]))?;
    need(
        ui_ipc(ctx, "prepare", &[])? == "true",
        "Application assignment control not focused",
    )?;
    ctx.key(&["-k", "Return"])?;
    wait("two sticky editor windows", || {
        Ok(sticky(ctx, "membership-editor", 2)?.then_some(()))
    })?;
    Ok(())
}
pub(super) fn refresh(ctx: &mut Context) -> Result<()> {
    wait("Overview settled", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    ui_ipc(ctx, "refresh", &[])?;
    wait("active membership Overview", || {
        let value = ctx.ui()?;
        Ok((value["busy"] == false
            && value["current"]["allDesktopMembership"]["status"] == "active")
            .then_some(()))
    })?;
    need(
        ctx.ui()?["error"].as_str().unwrap_or("").is_empty(),
        "Overview reported error",
    )?;
    ctx.picture("overview.png")?;
    ui_ipc(ctx, "close", &[])?;
    Ok(())
}
pub(super) fn future(ctx: &mut Context, first: &Value) -> Result<Value> {
    ctx.checked("workspace \"2\"; move workspace to output HEADLESS-1")?;
    wait("editor workspace two", || {
        Ok((ctx.row(&first["id"])?["workspace"] == "2").then_some(()))
    })?;
    need(
        ctx.row(&first["id"])?["output"] == "HEADLESS-1",
        "Editor moved output",
    )?;
    let third = ctx.foot("membership-editor", "future")?;
    wait("third sticky editor", || {
        Ok(sticky(ctx, "membership-editor", 3)?.then_some(()))
    })?;
    Ok(third)
}
pub(super) fn output(ctx: &mut Context, first: &Value) -> Result<Value> {
    ctx.checked("focus output HEADLESS-2; workspace \"3\"; move workspace to output HEADLESS-2")?;
    let fourth = ctx.foot("membership-editor", "other-output")?;
    wait("fourth sticky editor", || {
        Ok(sticky(ctx, "membership-editor", 4)?.then_some(()))
    })?;
    need(
        ctx.row(&first["id"])?["output"] == "HEADLESS-1",
        "First editor cloned across displays",
    )?;
    ctx.checked("workspace \"4\"; move workspace to output HEADLESS-2")?;
    wait("fourth editor workspace", || {
        Ok((ctx.row(&fourth["id"])?["workspace"] == "4").then_some(()))
    })?;
    need(
        ctx.row(&first["id"])?["workspace"] == "2",
        "First editor workspace changed",
    )?;
    Ok(fourth)
}
pub(super) fn restart(
    ctx: &mut Context,
    first: &Value,
    preexisting: &Value,
    watch: usize,
    third: &Value,
    fourth: &Value,
) -> Result<()> {
    ctx.children[watch].stop(libc::SIGTERM)?;
    watcher(ctx, "watch-restarted")?;
    assign(ctx, first, "none", None)?;
    wait("managed stickiness cleared", || {
        Ok([first, third, fourth]
            .iter()
            .all(|n| native_id(ctx, &n["id"]).is_ok_and(|row| row["sticky"] == false))
            .then_some(()))
    })?;
    need(
        native_id(ctx, &preexisting["id"])?["sticky"] == true,
        "Preexisting sticky state lost",
    )?;
    Ok(())
}
