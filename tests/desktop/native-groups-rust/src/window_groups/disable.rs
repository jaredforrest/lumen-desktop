use super::*;

pub(super) fn minimize(ctx: &mut Context) -> Result<()> {
    act(ctx, "select", &group(ctx, 1)?["id"].to_string(), true, None)?;
    let owner_group = group(ctx, 0)?["id"].clone();
    ctx.sway(
        &format!("[con_id={}] lumen_window minimize", ctx.captured[0]["id"]),
        true,
    )?;
    ensure(
        group(ctx, 2)?["id"] == owner_group && group_hidden(&group(ctx, 2)?)?,
        "Minimised owner changed modal group",
    )?;
    ctx.sway(
        &format!("[con_id={}] scratchpad show", ctx.captured[0]["id"]),
        true,
    )?;
    ensure(
        group(ctx, 0)?["id"] == owner_group,
        "Scratchpad changed group ownership",
    )?;
    Ok(())
}

pub(super) fn hide(ctx: &mut Context) -> Result<[Value; 2]> {
    ctx.sway(
        &format!("[con_id={}] lumen_window minimize", ctx.captured[1]["id"]),
        true,
    )?;
    ctx.sway(
        &format!("[con_id={}] lumen_window hide", ctx.captured[3]["id"]),
        true,
    )?;
    let hidden = [
        ctx.window(1)?.ok_or("Window 1 missing")?,
        ctx.window(3)?.ok_or("Window 3 missing")?,
    ];
    Ok(hidden)
}

pub(super) fn disable(ctx: &mut Context) -> Result<Value> {
    act(ctx, "off", "", true, None)?;
    ensure(!truth(&state(ctx)?["enabled"]), "Group mode stayed enabled")?;
    let off = state(ctx)?;
    ensure(
        off["groups"].as_array().is_some_and(Vec::is_empty),
        "Disabled native groups retained membership rows",
    )?;
    for n in 0..4 {
        let row = ctx.window(n)?.ok_or("Group member missing after disable")?;
        ensure(
            row["lumen_state"]["group_member"] == false
                && row["lumen_state"]["group_hidden"] == false,
            "Group-owned membership or visibility mask survived disable",
        )?;
    }
    Ok(off)
}

pub(super) fn verify_hidden(
    ctx: &mut Context,
    before: &[Value],
    hidden: &[Value; 2],
    off: &Value,
) -> Result<()> {
    for (index, n) in [1, 3].into_iter().enumerate() {
        let after = ctx.window(n)?.ok_or("Window missing")?;
        save(
            &ctx.opt
                .output
                .join(format!("group-off-independent-state-{n}.json")),
            &json!({"nativeBefore":hidden[index],"nativeAfter":after,
                    "independentBefore":independent_state(&hidden[index]),"independentAfter":independent_state(&after),
                    "groups":off}),
        )?;
        ensure(
            independent_state(&after) == independent_state(&hidden[index]),
            "Independent hide state changed",
        )?;
    }
    for n in [0, 2] {
        ensure(
            placement(ctx, n)? == before[n],
            format!("Native placement changed for {n}"),
        )?;
    }
    Ok(())
}

pub(super) fn restore(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!("[con_id={}] scratchpad show", ctx.captured[1]["id"]),
        true,
    )?;
    ctx.sway(
        &format!("[con_id={}] lumen_window unhide", ctx.captured[3]["id"]),
        true,
    )?;
    Ok(())
}

pub(super) fn show_desktop(ctx: &mut Context) -> Result<()> {
    act(ctx, "on", "", true, None)?;
    ctx.sway("lumen_window show-desktop-on", true)?;
    ensure(
        state(ctx)?["groups"]
            .as_array()
            .ok_or("Groups")?
            .iter()
            .all(|g| truth(&g["suspended"])),
        "Show Desktop failed to suspend groups",
    )?;
    act(ctx, "off", "", true, None)?;
    ctx.sway("lumen_window show-desktop-off", true)?;
    for n in 0..4 {
        ensure(
            ctx.window(n)?.ok_or("Window missing")?["pid"] == ctx.captured[n]["pid"],
            "Document PID changed",
        )?;
    }
    Ok(())
}
