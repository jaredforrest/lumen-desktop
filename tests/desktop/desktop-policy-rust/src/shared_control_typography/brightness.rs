use super::*;
fn move_to_slider(ctx: &mut Context, pid: u32) -> Result<()> {
    let node = find_node(&ctx.tree()?, |row| {
        row["pid"] == pid && row["name"] == "Shared Controls"
    })
    .ok_or("Shared Controls node missing")?;
    let row = state(ctx)?;
    let rect = &row["slider"];
    let x = number(&node["rect"]["x"])? as f64
        + number(&node["window_rect"]["x"])? as f64
        + rect["x"].as_f64().ok_or("Slider x")?
        + rect["width"].as_f64().ok_or("Slider width")? / 2.0;
    let y = number(&node["rect"]["y"])? as f64
        + number(&node["window_rect"]["y"])? as f64
        + rect["y"].as_f64().ok_or("Slider y")?
        + rect["height"].as_f64().ok_or("Slider height")? / 2.0;
    ctx.move_pointer((x, y))?;
    Ok(())
}
pub(super) fn show(ctx: &mut Context, pid: u32, cases: &mut Vec<Value>) -> Result<()> {
    ctx.ipc("open", &["Brightness"])?;
    wait("brightness window", || active(ctx))?;
    wait("brightness slider", || {
        Ok((state(ctx)?["slider"].is_object()).then_some(()))
    })?;
    ctx.ipc("focus", &["Display brightness"])?;
    focused(ctx, "Display brightness")?;
    move_to_slider(ctx, pid)?;
    wait("brightness tooltip", || {
        Ok((state(ctx)?["tooltip"]["opened"] == true).then_some(()))
    })?;
    let row = state(ctx)?;
    bounded(&row, &row["tooltip"]["rect"])?;
    need(
        row["tooltip"]["pixelSize"] == 17,
        format!("Tooltip text scale missing: {row}"),
    )?;
    let painted = paint(ctx, pid, "Shared Controls", &row["tooltip"], "brightness")?;
    cases.push(json!({"kind":"Brightness","state":row,"painted":painted}));
    Ok(())
}
pub(super) fn dismiss(
    ctx: &Context,
    keyboard: &mut Keyboard,
    cases: &mut Vec<Value>,
) -> Result<()> {
    keyboard.key("Escape")?;
    let dismissed_tip = wait("brightness supplementary help dismissal", || {
        let row = state(ctx)?;
        Ok((row["tooltip"]["opened"] == false).then_some(row))
    })?;
    save(
        &ctx.opt.output.join("brightness-tooltip-dismissed.json"),
        &dismissed_tip,
    )?;
    need(
        dismissed_tip["visible"] == true && dismissed_tip["active"] == true,
        "Supplementary help dismissal also closed its owner",
    )?;
    cases.push(json!({"kind":"BrightnessTooltipDismissal","state":dismissed_tip}));
    keyboard.key("Escape")?;
    wait("brightness owner dismissal after help", || {
        Ok((state(ctx)?["visible"] == false).then_some(()))
    })?;
    Ok(())
}
