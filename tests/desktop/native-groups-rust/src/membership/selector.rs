use super::*;

pub(super) fn reveal(ctx: &mut Context) -> Result<()> {
    start(ctx, 1)?;
    ctx.move_pointer(2., 300.)?;
    wait("selector reveal during drag", || {
        Ok(ui(ctx)?["surfaces"]
            .as_array()
            .filter(|a| {
                a.iter()
                    .any(|s| s["output"] == FIRST && truth(&s["revealed"]))
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn transfer(ctx: &mut Context, target: &Value) -> Result<()> {
    let (x, y) = point(ctx, &format!("window-group-row-{target}"), FIRST)?;
    ctx.move_pointer(x, y)?;
    ensure(
        ui(ctx)?["drag"]["target"]["groupId"] == *target,
        "Cross-surface target lost",
    )?;
    ctx.release()?;
    wait("selector group add commit", || {
        Ok(drag_commits(ctx, 3)?.then_some(()))
    })?;
    ensure(
        group_id(ctx, 1)? == *target,
        "Selector dropped into wrong group",
    )?;
    Ok(())
}

pub(super) fn reveal_new(ctx: &mut Context) -> Result<()> {
    start(ctx, 1)?;
    ctx.move_pointer(2., 300.)?;
    wait("selector new-group reveal", || {
        Ok(ui(ctx)?["surfaces"]
            .as_array()
            .filter(|a| {
                a.iter()
                    .any(|s| s["output"] == FIRST && truth(&s["revealed"]))
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn create(ctx: &mut Context, target: &Value) -> Result<()> {
    let (x, y) = point(ctx, "selector-group-drop-new", FIRST)?;
    ctx.move_pointer(x, y)?;
    ensure(
        ui(ctx)?["drag"]["target"]["kind"] == "new",
        "Cross-surface New Group target lost",
    )?;
    ctx.release()?;
    wait("selector group detach commit", || {
        Ok(drag_commits(ctx, 4)?.then_some(()))
    })?;
    ensure(
        group_id(ctx, 1)? != *target,
        "Selector New Group kept old group",
    )?;
    Ok(())
}
