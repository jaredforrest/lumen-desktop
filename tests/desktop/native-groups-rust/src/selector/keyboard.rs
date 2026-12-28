use super::*;

pub(super) fn cancel(ctx: &mut Context, initial: &Value) -> Result<()> {
    ctx.sway(&format!("[con_id={}] focus", ctx.captured[0]["id"]), true)?;
    wait("focused first output", || {
        Ok((ctx.ui()?["state"]["focusedOutput"] == FIRST).then_some(()))
    })?;
    shortcut(ctx)?;
    wait("keyboard selector", || {
        Ok(truth(&surface(ctx, FIRST)?["keyboard"]).then_some(()))
    })?;
    ctx.key(&["-k", "Down"])?;
    ctx.key(&["-k", "Escape"])?;
    wait("Escape selector cancel", || {
        Ok((!truth(&surface(ctx, FIRST)?["revealed"])).then_some(()))
    })?;
    ensure(
        ctx.groups()?["revision"] == *initial,
        "Escape changed membership",
    )?;
    Ok(())
}

pub(super) fn outside(ctx: &mut Context, initial: &Value) -> Result<()> {
    shortcut(ctx)?;
    wait("second keyboard selector", || {
        Ok(truth(&surface(ctx, FIRST)?["keyboard"]).then_some(()))
    })?;
    ctx.move_pointer(700., 700.)?;
    ctx.press()?;
    ctx.release()?;
    wait("outside selector click", || {
        Ok((!truth(&surface(ctx, FIRST)?["revealed"])).then_some(()))
    })?;
    ensure(
        ctx.groups()?["revision"] == *initial,
        "Outside click changed membership",
    )?;
    Ok(())
}

pub(super) fn commit(ctx: &mut Context, initial_h2: &Value) -> Result<()> {
    shortcut(ctx)?;
    wait("third keyboard selector", || {
        Ok(truth(&surface(ctx, FIRST)?["keyboard"]).then_some(()))
    })?;
    ctx.key(&["-k", "Down"])?;
    let v = surface(ctx, FIRST)?;
    let target = v["rows"][integer(&v["selected"])? as usize]["id"].clone();
    ctx.key(&["-k", "Return"])?;
    wait("keyboard group select", || {
        Ok((surface(ctx, FIRST)?["commits"] == 1).then_some(()))
    })?;
    ensure(
        group_selected(ctx, &target)? && group_selected(ctx, initial_h2)?,
        "Keyboard group selection crossed outputs",
    )?;
    Ok(())
}
