use super::*;

pub(super) fn contains(group: &Value, id: &Value) -> bool {
    group["members"]
        .as_array()
        .is_some_and(|m| m.iter().any(|member| member["id"] == *id))
}

pub(super) fn sticky(ctx: &mut Context) -> Result<()> {
    act(ctx, "on", "", true, None)?;
    ctx.sway(
        &format!("[con_id={}] sticky enable", ctx.captured[3]["id"]),
        true,
    )?;
    ensure(
        state(ctx)?["groups"]
            .as_array()
            .ok_or("Groups")?
            .iter()
            .all(|g| {
                g["members"]
                    .as_array()
                    .is_some_and(|m| m.iter().all(|member| member["id"] != ctx.captured[3]["id"]))
            })
            && !truth(
                &ctx.window(3)?.ok_or("Sticky window missing")?["lumen_state"]["group_hidden"],
            ),
        "Sticky window remained grouped",
    )?;
    Ok(())
}

pub(super) fn unstick(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!("[con_id={}] sticky disable", ctx.captured[3]["id"]),
        true,
    )?;
    wait("unsticky group", || {
        Ok(state(ctx)?["groups"]
            .as_array()
            .filter(|groups| groups.iter().any(|g| contains(g, &ctx.captured[3]["id"])))
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn fullscreen(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!("[con_id={}] fullscreen enable", ctx.captured[0]["id"]),
        true,
    )?;
    ensure(
        truth(&group(ctx, 0)?["suspended"]),
        "Fullscreen group not suspended",
    )?;
    act(
        ctx,
        "select",
        &group(ctx, 0)?["id"].to_string(),
        false,
        None,
    )?;
    Ok(())
}

pub(super) fn paired(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!("[con_id={}] fullscreen disable", ctx.captured[0]["id"]),
        true,
    )?;
    ctx.sway(
        &format!(
            "lumen_pair create {} {}",
            ctx.captured[1]["id"], ctx.captured[3]["id"]
        ),
        true,
    )?;
    ensure(
        truth(&group(ctx, 1)?["suspended"]),
        "Paired group not suspended",
    )?;
    act(
        ctx,
        "select",
        &group(ctx, 1)?["id"].to_string(),
        false,
        None,
    )?;
    ctx.sway(&format!("lumen_pair leave {}", ctx.captured[1]["id"]), true)?;
    Ok(())
}

pub(super) fn lock(ctx: &mut Context) -> Result<usize> {
    let locker = ctx.opt.locker.clone();
    let lock_index = ctx.launch(&locker, &[], "locker.log", true)?;
    wait("native session lock", || {
        Ok(truth(&state(ctx)?["locked"]).then_some(()))
    })?;
    act(ctx, "off", "", false, None)?;
    ensure(
        truth(&state(ctx)?["enabled"]),
        "Lock allowed group mutation",
    )?;
    Ok(lock_index)
}

pub(super) fn unlock(ctx: &mut Context, lock_index: usize) -> Result<()> {
    ctx.write(lock_index, "u\n")?;
    wait("locker exit", || {
        Ok(ctx.procs[lock_index]
            .0
            .try_wait()?
            .filter(|s| s.success())
            .map(|_| ()))
    })?;
    wait("native unlock", || {
        Ok((!truth(&state(ctx)?["locked"])).then_some(()))
    })?;
    ensure(truth(&state(ctx)?["enabled"]), "Unlock disabled grouping")?;
    Ok(())
}
