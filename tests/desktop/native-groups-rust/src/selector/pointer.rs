use super::*;

pub(super) fn target(ctx: &mut Context) -> Result<Value> {
    ctx.move_pointer(2., 300.)?;
    wait("pointer selector", || {
        Ok(truth(&surface(ctx, FIRST)?["revealed"]).then_some(()))
    })?;
    let target = surface(ctx, FIRST)?["rows"]
        .as_array()
        .ok_or("Rows")?
        .iter()
        .find(|r| !truth(&r["selected"]))
        .ok_or("No unselected group")?["id"]
        .clone();
    Ok(target)
}

pub(super) fn cancel(ctx: &mut Context, target: &Value) -> Result<Value> {
    let before = ctx.groups()?["revision"].clone();
    let (x, y) = point(ctx, FIRST, &format!("window-group-row-{target}"))?;
    ctx.move_pointer(x, y)?;
    ctx.press()?;
    ctx.key(&["-k", "Escape"])?;
    ctx.release()?;
    ensure(
        ctx.groups()?["revision"] == before,
        "Held row Escape changed membership",
    )?;
    Ok(before)
}

pub(super) fn commit(ctx: &mut Context, target: &Value, before: &Value) -> Result<()> {
    ctx.move_pointer(700., 700.)?;
    ctx.move_pointer(2., 300.)?;
    wait("selector re-reveal", || {
        Ok(truth(&surface(ctx, FIRST)?["revealed"]).then_some(()))
    })?;
    let (x, y) = point(ctx, FIRST, &format!("window-group-row-{target}"))?;
    ctx.move_pointer(x, y)?;
    ctx.press()?;
    ensure(
        ctx.groups()?["revision"] == *before,
        "Press committed before release",
    )?;
    ctx.release()?;
    wait("pointer group select", || {
        Ok((surface(ctx, FIRST)?["commits"] == 2).then_some(()))
    })?;
    ensure(group_selected(ctx, target)?, "Pointer selected wrong group")?;
    Ok(())
}
