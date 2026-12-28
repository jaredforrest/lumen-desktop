use super::*;

pub(super) fn open(ctx: &mut Context) -> Result<()> {
    wait("group observer available", || {
        Ok(truth(&ui(ctx)?["state"]["available"]).then_some(()))
    })?;
    ctx.group_action("on")?;
    wait("groups enabled", || {
        Ok(truth(&ui(ctx)?["state"]["enabled"]).then_some(()))
    })?;
    let id = integer(&ctx.captured[1]["id"])?;
    ctx.ipc("open", &[&id.to_string()])?;
    wait("overview current revision", || {
        let v = ui(ctx)?;
        Ok(
            (truth(&v["visible"]) && !truth(&v["busy"]) && v["revision"] == v["state"]["revision"])
                .then_some(()),
        )
    })?;
    ensure(
        ui(ctx)?["error"].as_str().unwrap_or("").is_empty(),
        "Overview error",
    )?;
    Ok(())
}

pub(super) fn cancel(ctx: &mut Context, original: &Value, target: &Value) -> Result<Value> {
    let revision = ctx.groups()?["revision"].clone();
    start(ctx, 1)?;
    ensure(
        ctx.ipc("forgedOfferAccepted", &[])? == "false",
        "Forged drag offer accepted",
    )?;
    let (x, y) = point(ctx, &format!("group-drop-{target}"), "")?;
    ctx.move_pointer(x, y)?;
    ensure(
        ctx.groups()?["revision"] == revision,
        "Drag preview wrote membership",
    )?;
    ctx.key(&["-k", "Escape"])?;
    ctx.release()?;
    ensure(
        !truth(&ui(ctx)?["drag"]["active"]) && group_id(ctx, 1)? == *original,
        "Escape did not preserve source group",
    )?;
    Ok(revision)
}

pub(super) fn transfer(ctx: &mut Context, target: &Value, revision: &Value) -> Result<()> {
    start(ctx, 1)?;
    let (x, y) = point(ctx, &format!("group-drop-{target}"), "")?;
    ctx.move_pointer(x, y)?;
    ensure(
        ui(ctx)?["drag"]["target"]["groupId"] == *target && ctx.groups()?["revision"] == *revision,
        "Target preview incorrect",
    )?;
    ctx.picture("membership-preview.png")?;
    ctx.release()?;
    wait("overview group add commit", || {
        Ok(drag_commits(ctx, 1)?.then_some(()))
    })?;
    ensure(
        group_id(ctx, 1)? == *target,
        "Overview dropped into wrong group",
    )?;
    Ok(())
}

pub(super) fn navigate(ctx: &mut Context) -> Result<()> {
    ready(ctx)?;
    ensure(
        ctx.ipc(
            "focusControl",
            &[&format!("group-drag-{}", ctx.captured[1]["id"])],
        )? == "true",
        "Keyboard group handle absent",
    )?;
    ctx.key(&["-k", "space"])?;
    wait("keyboard membership drag", || {
        let d = ui(ctx)?["drag"].clone();
        Ok((truth(&d["active"]) && truth(&d["keyboard"])).then_some(()))
    })?;
    Ok(())
}

pub(super) fn commit(ctx: &mut Context, target: &Value) -> Result<()> {
    ensure(
        ui(ctx)?["drag"]["destinations"][0]["kind"] == "new",
        "Keyboard New Group option absent",
    )?;
    ctx.key(&["-k", "Return"])?;
    wait("keyboard detach commit", || {
        Ok(drag_commits(ctx, 2)?.then_some(()))
    })?;
    ensure(
        group_id(ctx, 1)? != *target,
        "Keyboard detach kept old group",
    )?;
    Ok(())
}
