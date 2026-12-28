use super::*;

pub(super) fn capability(ctx: &mut Context) -> Result<()> {
    if ctx.opt.effects {
        ensure(
            fs::read_to_string(ctx.opt.output.join("sway.log"))?.contains("llvmpipe"),
            "Effects provider did not prove software renderer",
        )?;
    }
    ensure(
        ctx.native("get_version")?["native_window_group_presentation"] == true,
        "Provider lacks explicit presentation capability",
    )?;
    ensure(
        ctx.groups()?["window_mode"] == "all_together" && ctx.groups()?["enabled"] == false,
        "Default presentation changed",
    )?;
    Ok(())
}

pub(super) fn configure(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!(
            "[con_id={}] move container to workspace 1",
            ctx.captured[3]["id"]
        ),
        true,
    )?;
    ctx.sway("workspace 1; focus output HEADLESS-1", true)?;
    ctx.group_action("on")?;
    let group = ctx.group(0)?["id"].clone();
    for n in [1, 3] {
        ctx.group_action(&format!(
            "add {group} {} {}",
            ctx.captured[n]["id"], ctx.captured[n]["pid"]
        ))?;
    }
    ctx.group_action(&format!("select {group}"))?;
    ensure(
        ctx.group(0)?["members"]
            .as_array()
            .is_some_and(|m| m.len() == 4),
        "Owner/transient membership lost",
    )?;
    Ok(())
}

pub(super) fn arrange(ctx: &mut Context) -> Result<Value> {
    for (n, (x, y)) in [
        (0, (20, 40)),
        (1, (400, 40)),
        (2, (20, 360)),
        (3, (800, 40)),
    ] {
        ctx.sway(
            &format!("[con_id={}] move position {x} {y}", ctx.captured[n]["id"]),
            true,
        )?;
    }
    focus(ctx, 0)?;
    focus(ctx, 1)?;
    expected(ctx, &[false, false, false, false])?;
    let geometry = placements(ctx)?;
    save(
        &ctx.opt.output.join("all-before.json"),
        &ctx.native("get_tree")?,
    )?;
    Ok(geometry)
}

pub(super) fn mask(ctx: &mut Context, geometry: &Value) -> Result<()> {
    mode(ctx, "one_at_a_time")?;
    expected(ctx, &[true, false, true, false])?;
    ensure(
        placements(ctx)? == *geometry,
        "Mode changed native placement or independent hide reasons",
    )?;
    ctx.picture("one-second")?;
    Ok(())
}

pub(super) fn modal(ctx: &mut Context) -> Result<usize> {
    focus(ctx, 0)?;
    expected(ctx, &[false, true, false, false])?;
    let client_pid = ctx.captured[0]["pid"]
        .as_u64()
        .ok_or("Native client PID missing")?;
    let client = ctx
        .procs
        .iter()
        .position(|p| u64::from(p.0.id()) == client_pid)
        .ok_or("Owned client process missing")?;
    ctx.write(client, "modal\n")?;
    wait("actual modal owner child", || {
        Ok((window(ctx, 2)?["lumen_relationships"]["modal"] == true).then_some(()))
    })?;
    Ok(client)
}

pub(super) fn restore(ctx: &mut Context, client: usize) -> Result<()> {
    focus(ctx, 1)?;
    focus(ctx, 0)?;
    wait("native modal focus redirection", || {
        Ok((window(ctx, 2)?["focused"] == true).then_some(()))
    })?;
    expected(ctx, &[false, true, false, false])?;
    ctx.write(client, "unmodal\n")?;
    wait("actual modal ended", || {
        Ok((window(ctx, 2)?["lumen_relationships"]["modal"] == false).then_some(()))
    })?;
    Ok(())
}

pub(super) fn fullscreen(ctx: &mut Context) -> Result<()> {
    focus(ctx, 0)?;
    ctx.sway(
        &format!("[con_id={}] fullscreen enable", ctx.captured[0]["id"]),
        true,
    )?;
    wait("fullscreen suspends masking", || {
        Ok(truth(&ctx.group(0)?["suspended"]).then_some(()))
    })?;
    expected(ctx, &[false, false, false, false])?;
    mode(ctx, "all_together")?;
    mode(ctx, "one_at_a_time")?;
    ensure(
        window(ctx, 0)?["fullscreen_mode"] == 1,
        "Mode change cleared fullscreen",
    )?;
    ctx.sway(
        &format!("[con_id={}] fullscreen disable", ctx.captured[0]["id"]),
        true,
    )?;
    expected(ctx, &[false, true, false, false])?;
    Ok(())
}

pub(super) fn hide(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!("[con_id={}] lumen_window minimize", ctx.captured[1]["id"]),
        true,
    )?;
    ensure(
        window(ctx, 1)?["lumen_state"]["minimised"] == true,
        "Minimize reason absent",
    )?;
    mode(ctx, "all_together")?;
    mode(ctx, "one_at_a_time")?;
    ensure(
        window(ctx, 1)?["lumen_state"]["minimised"] == true,
        "Presentation cleared independent minimize reason",
    )?;
    ctx.sway(
        &format!("[con_id={}] lumen_window restore", ctx.captured[1]["id"]),
        true,
    )?;
    focus(ctx, 1)?;
    expected(ctx, &[true, false, true, false])?;
    Ok(())
}

pub(super) fn toggle(ctx: &mut Context) -> Result<()> {
    mode(ctx, "all_together")?;
    focus(ctx, 1)?;
    mode(ctx, "one_at_a_time")?;
    expected(ctx, &[true, false, true, false])?;
    ctx.group_action("off")?;
    focus(ctx, 0)?;
    ctx.group_action("on")?;
    let fresh = ctx.group(0)?["id"].clone();
    for n in [1, 3] {
        ctx.group_action(&format!(
            "add {fresh} {} {}",
            ctx.captured[n]["id"], ctx.captured[n]["pid"]
        ))?;
    }
    focus(ctx, 0)?;
    expected(ctx, &[false, true, false, false])?;
    Ok(())
}
