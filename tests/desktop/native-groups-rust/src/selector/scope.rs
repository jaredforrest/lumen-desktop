use super::*;

pub(super) fn replace_workspace(ctx: &mut Context) -> Result<(Value, Value)> {
    ctx.move_pointer(700., 700.)?;
    ctx.move_pointer(2., 300.)?;
    wait("scope selector reveal", || {
        Ok(truth(&surface(ctx, FIRST)?["revealed"]).then_some(()))
    })?;
    let old = surface(ctx, FIRST)?["capture"].clone();
    let gid = surface(ctx, FIRST)?["rows"][0]["id"].clone();
    ctx.sway("workspace 2", true)?;
    wait("workspace change closes selector", || {
        Ok((!truth(&surface(ctx, FIRST)?["visible"])).then_some(()))
    })?;
    Ok((old, gid))
}

pub(super) fn verify_workspace(ctx: &mut Context, old: &Value, gid: &Value) -> Result<()> {
    ctx.sway(
        &format!(
            "lumen_window groups {} select-scoped {gid} {} \"{FIRST}\"",
            ctx.groups()?["revision"],
            old["workspace"]
        ),
        false,
    )?;
    let workspaces = ctx.native("get_workspaces")?;
    ensure(
        workspaces
            .as_array()
            .ok_or("Workspaces")?
            .iter()
            .find(|w| truth(&w["focused"]))
            .is_some_and(|w| w["name"] == "2"),
        "Rejected scope changed workspace",
    )?;
    Ok(())
}

pub(super) fn second_output(ctx: &mut Context, initial_h2: &Value) -> Result<()> {
    ctx.sway("workspace 1", true)?;
    wait("first selector restored", || {
        Ok(truth(&surface(ctx, FIRST)?["visible"]).then_some(()))
    })?;
    ctx.ipc("begin", &[SECOND])?;
    wait("second output keyboard selector", || {
        Ok(truth(&surface(ctx, SECOND)?["keyboard"]).then_some(()))
    })?;
    ensure(
        surface(ctx, SECOND)?["rows"]
            .as_array()
            .ok_or("Second rows")?
            .iter()
            .all(|r| r["id"] == *initial_h2),
        "Second output leaked first output groups",
    )?;
    Ok(())
}

pub(super) fn remove_output(ctx: &mut Context) -> Result<()> {
    ctx.sway("output HEADLESS-2 disable", true)?;
    wait("removed output selector", || {
        Ok(ctx.ui()?["surfaces"]
            .as_array()
            .filter(|a| a.iter().all(|s| s["output"] != SECOND))
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn lock(ctx: &mut Context) -> Result<usize> {
    ctx.ipc("begin", &[FIRST])?;
    wait("first keyboard selector before lock", || {
        Ok(truth(&surface(ctx, FIRST)?["keyboard"]).then_some(()))
    })?;
    let locker = ctx.opt.locker.clone();
    let index = ctx.launch(&locker, &[], "locker.log", true)?;
    wait("native lock hides selector", || {
        let v = ctx.ui()?;
        Ok(
            (truth(&v["state"]["locked"]) && !truth(&surface(ctx, FIRST)?["visible"]))
                .then_some(()),
        )
    })?;
    ensure(
        !truth(&surface(ctx, FIRST)?["revealed"]),
        "Locked selector revealed",
    )?;
    Ok(index)
}

pub(super) fn unlock(ctx: &mut Context, index: usize) -> Result<()> {
    ctx.write(index, "u\n")?;
    wait("locker exit", || {
        Ok(ctx.procs[index]
            .0
            .try_wait()?
            .filter(|s| s.success())
            .map(|_| ()))
    })?;
    wait("unlock restores concealed selector", || {
        let s = surface(ctx, FIRST)?;
        Ok((truth(&s["visible"]) && !truth(&s["revealed"])).then_some(()))
    })?;
    Ok(())
}

pub(super) fn observer_lost(ctx: &mut Context) -> Result<()> {
    ctx.ipc("begin", &[FIRST])?;
    wait("selector before observer loss", || {
        Ok(truth(&surface(ctx, FIRST)?["keyboard"]).then_some(()))
    })?;
    ctx.ipc("stopObserver", &[])?;
    wait("observer loss hides selector", || {
        let v = ctx.ui()?;
        Ok(
            (!truth(&v["state"]["available"]) && !truth(&surface(ctx, FIRST)?["visible"]))
                .then_some(()),
        )
    })?;
    ensure(
        !truth(&surface(ctx, FIRST)?["revealed"]),
        "Observer loss left selector revealed",
    )?;
    Ok(())
}
