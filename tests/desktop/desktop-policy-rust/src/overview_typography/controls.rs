use super::*;
fn open(ctx: &Context, mode: &str, small: bool) -> Result<()> {
    ctx.ipc("open", &[mode, if small { "true" } else { "false" }])?;
    wait("Overview two private windows", || {
        let row = state(ctx)?;
        Ok((row["visible"] == true
            && row["active"] == true
            && row["count"] == 2
            && row["width"] == if small { 560 } else { 880 })
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn search(ctx: &Context, action_path: &Path, mode: &str, small: bool) -> Result<Value> {
    open(ctx, mode, small)?;
    type_query(ctx)?;
    let before = actions(action_path)?.len();
    ctx.key(&["-k", "Return"])?;
    wait("captured Overview focus", || {
        Ok(
            (actions(action_path)?.len() == before + 1 && state(ctx)?["visible"] == false)
                .then_some(()),
        )
    })?;
    need(
        actions(action_path)?.last() == Some(&json!({"action":"focus","id":102,"pid":12})),
        "Wrong Overview focus intent",
    )?;
    Ok(json!({"mode":mode,"small":small,"case":"physical-search-selection-captured-focus"}))
}
fn reopen(ctx: &Context, mode: &str, small: bool) -> Result<()> {
    ctx.ipc("open", &[mode, if small { "true" } else { "false" }])?;
    wait("Overview reopened", || {
        Ok((state(ctx)?["active"] == true && state(ctx)?["visible"] == true).then_some(()))
    })?;
    Ok(())
}
pub(super) fn footer(ctx: &Context, shell_pid: u32, mode: &str, small: bool) -> Result<Value> {
    reopen(ctx, mode, small)?;
    expand_management(ctx)?;
    ctx.ipc("focus", &["Assign Application"])?;
    let row = focused(ctx, "Assign Application")?;
    revealed(&row)?;
    let paint = painted(ctx, shell_pid, &format!("{mode}-{small}-footer"))?;
    ctx.key(&["-k", "Tab"])?;
    let row = focused(ctx, "Order desktops by recent use")?;
    revealed(&row)?;
    let recent = painted(ctx, shell_pid, &format!("{mode}-{small}-recent-order"))?;
    ctx.key(&["-M", "shift", "-k", "Tab", "-m", "shift"])?;
    focused(ctx, "Assign Application")?;
    Ok(
        json!({"mode":mode,"small":small,"case":"footer-tab-and-backtab-revealed","paint":paint,"recent":recent}),
    )
}
fn position(ctx: &mut Context, shell_pid: u32) -> Result<()> {
    let viewport = &state(ctx)?["viewport"]["rect"];
    let (x, y) = (
        viewport["x"].as_f64().ok_or("Missing viewport x")?
            + viewport["width"].as_f64().ok_or("Missing viewport width")? / 2.0,
        viewport["y"].as_f64().ok_or("Missing viewport y")?
            + viewport["height"]
                .as_f64()
                .ok_or("Missing viewport height")?
                / 2.0,
    );
    let node = find_node(&ctx.tree()?, |node| {
        node["pid"] == shell_pid && node["name"] == "Window Overview"
    })
    .ok_or("Missing Overview node")?;
    ctx.move_pointer((
        number(&node["rect"]["x"])? as f64 + x,
        number(&node["rect"]["y"])? as f64 + y,
    ))?;
    Ok(())
}
pub(super) fn wheel(ctx: &mut Context, shell_pid: u32, mode: &str, small: bool) -> Result<Value> {
    let before = state(ctx)?["viewport"]["contentY"]
        .as_f64()
        .ok_or("Missing Overview scroll")?;
    need(before > 0.0, "Constrained Overview should scroll to footer")?;
    position(ctx, shell_pid)?;
    ctx.pointer_command("w -1")?;
    wait("Overview wheel scroll", || {
        Ok((state(ctx)?["viewport"]["contentY"]
            .as_f64()
            .is_some_and(|v| v < before))
        .then_some(()))
    })?;
    Ok(
        json!({"mode":mode,"small":small,"case":"real-wheel-scroll","before":before,"after":state(ctx)?}),
    )
}
fn open_groups(ctx: &Context) -> Result<()> {
    ctx.ipc("focus", &["Manage window groups"])?;
    focused(ctx, "Manage window groups")?;
    ctx.key(&["-k", "space"])?;
    wait("Overview groups dialog", || {
        Ok(
            (state(ctx)?["groupOpen"] == true && state(ctx)?["focus"] == "Window group")
                .then_some(()),
        )
    })?;
    for name in [
        "Select window group 1",
        "Add selected window to group 1",
        "Create group from selected window",
        "Close window groups",
    ] {
        ctx.key(&["-k", "Tab"])?;
        focused(ctx, name)?;
    }
    Ok(())
}
pub(super) fn groups(ctx: &Context, shell_pid: u32, mode: &str, small: bool) -> Result<Value> {
    open_groups(ctx)?;
    let paint = painted(ctx, shell_pid, &format!("{mode}-{small}-groups"))?;
    ctx.key(&["-k", "Escape"])?;
    wait("Overview dialog Escape", || {
        Ok(
            (state(ctx)?["groupOpen"] == false && state(ctx)?["focus"] == "Manage window groups")
                .then_some(()),
        )
    })?;
    ctx.key(&["-k", "Escape"])?;
    wait("Overview Escape", || {
        Ok((state(ctx)?["visible"] == false).then_some(()))
    })?;
    Ok(
        json!({"mode":mode,"small":small,"case":"physical-group-dialog-tab-escape-focus-return","paint":paint}),
    )
}
fn type_query(ctx: &Context) -> Result<()> {
    ctx.ipc("focus", &["Find a window"])?;
    focused(ctx, "Find a window")?;
    ctx.call("wtype", &["private"])?;
    wait("physical Overview search", || {
        Ok((state(ctx)?["query"] == "private" && state(ctx)?["count"] == 2).then_some(()))
    })?;
    ctx.key(&["-k", "Down"])?;
    Ok(())
}

fn expand_management(ctx: &Context) -> Result<()> {
    if state(ctx)?["managementExpanded"] == true {
        return Ok(());
    }
    let toggle = "Show desktop management";
    ctx.ipc("focus", &[toggle])?;
    focused(ctx, toggle)?;
    ctx.key(&["-k", "space"])?;
    wait("desktop management expanded", || {
        Ok((state(ctx)?["managementExpanded"] == true).then_some(()))
    })
}
