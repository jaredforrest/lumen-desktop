use super::*;
pub(super) fn restore(ctx: &mut Context, pid: u32) -> Result<i64> {
    let node = help(ctx, pid)?.ok_or("Missing Help native node")?;
    let id = number(&node["id"])?;
    ctx.checked(&format!("[con_id={id}] lumen_window minimize"))?;
    wait("native minimize", || {
        Ok((ctx
            .find(&json!(id))?
            .is_some_and(|r| r["lumen_state"]["minimised"] == true))
        .then_some(()))
    })?;
    ctx.checked(&format!("[con_id={id}] scratchpad show, focus"))?;
    ready(ctx, "native restore", |r| r["help"]["active"] == true)?;
    need(
        help(ctx, pid)?.is_some_and(|r| r["lumen_state"]["minimised"] != true),
        "Native restore stayed minimized",
    )?;
    Ok(id)
}
pub(super) fn switch(ctx: &mut Context, keyboard: &mut Keyboard, id: i64) -> Result<()> {
    ctx.checked(&format!(
        "[con_id={id}] move container to workspace number 2"
    ))?;
    keyboard.logo_number(2)?;
    wait("physical workspace 2", || {
        Ok((workspace(ctx)? == "2").then_some(()))
    })?;
    keyboard.logo_number(1)?;
    wait("physical workspace 1", || {
        Ok((workspace(ctx)? == "1").then_some(()))
    })?;
    ctx.checked(&format!(
        "[con_id={id}] move container to workspace number 1, focus"
    ))?;
    ready(ctx, "Help focus after workspace", |r| {
        r["help"]["active"] == true
    })?;
    Ok(())
}
pub(super) fn cancel(ctx: &Context, keyboard: &mut Keyboard) -> Result<()> {
    for action in ["suspend", "reboot", "poweroff", "logout"] {
        for key in ["Return", "Escape"] {
            ctx.ipc("showSession", &[action])?;
            ready(ctx, "default session Cancel", |r| {
                r["session"]["active"] == true && r["session"]["focus"] == "Cancel"
            })?;
            keyboard.key(key)?;
            ready(ctx, "physical session Cancel", |r| {
                r["session"]["visible"] == false
            })?;
            need(
                state(ctx)?["session"]["confirmations"] == 0,
                format!("{action} {key} confirmed unexpectedly"),
            )?;
        }
    }
    Ok(())
}
pub(super) fn confirm(ctx: &mut Context, keyboard: &mut Keyboard, id: i64) -> Result<()> {
    ctx.ipc("showSession", &["suspend"])?;
    ready(ctx, "Sleep cancellation default", |r| {
        r["session"]["focus"] == "Cancel"
    })?;
    keyboard.key("Tab")?;
    ready(ctx, "deliberate Sleep focus", |r| {
        r["session"]["focus"] == "Sleep"
    })?;
    keyboard.key("Return")?;
    ready(ctx, "Sleep confirmed", |r| {
        r["session"]["visible"] == false && r["session"]["confirmations"] == 1
    })?;
    ctx.checked(&format!("[con_id={id}] focus"))?;
    ready(ctx, "Help focus after cancellation", |r| {
        r["help"]["active"] == true
    })?;
    Ok(())
}
pub(super) fn normalize(ctx: &Context, pid: u32) -> Result<Value> {
    let settled = ready(ctx, "final Dock settlement", |r| {
        settled(r) && r["dock"]["keyboard"] == false
    })?;
    let node = help(ctx, pid)?.ok_or("Help missing at final state")?;
    let normalized = json!({"helpGeometry":node["rect"],"helpActive":settled["help"]["active"],
            "workspace":workspace(ctx)?,"helpVisible":settled["help"]["visible"],"query":settled["help"]["query"],
            "actions":settled["actions"],"confirmations":settled["session"]["confirmations"],
            "notifications":settled["notifications"]["rows"],"hudVisible":settled["hud"]["visible"],
            "dockKeyboard":settled["dock"]["keyboard"]});
    Ok(normalized)
}
