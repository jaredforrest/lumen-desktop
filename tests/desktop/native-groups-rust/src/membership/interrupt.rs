use super::*;

pub(super) fn outside(ctx: &mut Context, original: &Value) -> Result<()> {
    let revision = ctx.groups()?["revision"].clone();
    start(ctx, 1)?;
    ctx.move_pointer(900., 700.)?;
    ctx.release()?;
    ensure(
        ctx.groups()?["revision"] == revision && group_id(ctx, 1)? == *original,
        "Outside release changed membership",
    )?;
    Ok(())
}

pub(super) fn stale(ctx: &mut Context, original: &Value) -> Result<()> {
    start(ctx, 1)?;
    let group0 = group_id(ctx, 0)?;
    let id0 = ctx.captured[0]["id"].clone();
    let pid0 = ctx.captured[0]["pid"].clone();
    ctx.group_action(&format!("remove {group0} {id0} {pid0}"))?;
    wait("independent revision cancels drag", || {
        Ok((!truth(&ui(ctx)?["drag"]["active"])).then_some(()))
    })?;
    ctx.release()?;
    ensure(
        group_id(ctx, 1)? == *original && drag_commits(ctx, 4)?,
        "Independent revision retargeted source",
    )?;
    Ok(())
}

pub(super) fn hide(ctx: &mut Context, original: &Value) -> Result<Value> {
    start(ctx, 1)?;
    let source = ui(ctx)?["drag"]["source"].clone();
    ctx.sway("workspace 2", true)?;
    wait("workspace change cancels drag", || {
        Ok((!truth(&ui(ctx)?["drag"]["active"])).then_some(()))
    })?;
    ctx.release()?;
    ensure(
        group_id(ctx, 1)? == *original,
        "Workspace change retargeted source",
    )?;
    Ok(source)
}

pub(super) fn restore(ctx: &mut Context, original: &Value, source: &Value) -> Result<()> {
    ctx.sway(
        &format!(
            "lumen_window groups {} remove-scoped {original} {} \"{FIRST}\" {} {}",
            ctx.groups()?["revision"],
            source["workspace"],
            ctx.captured[1]["id"],
            ctx.captured[1]["pid"]
        ),
        false,
    )?;
    ctx.sway("workspace 1", true)?;
    ready(ctx)?;
    Ok(())
}

pub(super) fn lock(ctx: &mut Context, original: &Value) -> Result<()> {
    start(ctx, 1)?;
    let locker = ctx.opt.locker.clone();
    let index = ctx.launch(&locker, &[], "locker.log", true)?;
    wait("native lock cancels drag", || {
        let v = ui(ctx)?;
        Ok((truth(&v["state"]["locked"]) && !truth(&v["drag"]["active"])).then_some(()))
    })?;
    ctx.release()?;
    ctx.write(index, "u\n")?;
    wait("locker exit", || {
        Ok(ctx.procs[index]
            .0
            .try_wait()?
            .filter(|s| s.success())
            .map(|_| ()))
    })?;
    wait("native unlock", || {
        Ok((!truth(&ui(ctx)?["state"]["locked"])).then_some(()))
    })?;
    ensure(group_id(ctx, 1)? == *original, "Lock changed membership")?;
    Ok(())
}

pub(super) fn remove_output(ctx: &mut Context, original: &Value) -> Result<()> {
    start(ctx, 1)?;
    ctx.sway("output HEADLESS-1 disable", true)?;
    wait("output disconnect cancels drag", || {
        Ok((!truth(&ui(ctx)?["drag"]["active"])).then_some(()))
    })?;
    ctx.release()?;
    ensure(
        group_id(ctx, 1)? == *original,
        "Output disconnect changed membership",
    )?;
    for n in 0..4 {
        let now = ctx.window(n)?.ok_or("Native relationship window missing")?;
        ensure(
            now["id"] == ctx.captured[n]["id"] && now["pid"] == ctx.captured[n]["pid"],
            format!("Window {n} identity changed"),
        )?;
    }
    Ok(())
}
