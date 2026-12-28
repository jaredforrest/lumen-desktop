use super::*;
fn severity(ctx: &Context) -> Result<()> {
    for severity in ["error", "success", "warning"] {
        check_severity(ctx, severity)?;
    }
    Ok(())
}
fn check_severity(ctx: &Context, severity: &str) -> Result<()> {
    ctx.ipc("severity", &[severity])?;
    let prefix = format!("{}:", severity[..1].to_uppercase() + &severity[1..]);
    wait("visible severity and accessibility", || {
        let row = state(ctx)?;
        Ok((row["severity"] == severity
            && row["statusTexts"].as_array().is_some_and(|texts| {
                texts
                    .iter()
                    .any(|text| text.as_str().is_some_and(|text| text.contains(&prefix)))
            })
            && row["statusName"] == format!("{prefix} The request returned a result"))
        .then_some(()))
    })?;
    Ok(())
}
fn toggle(ctx: &Context) -> Result<()> {
    need(
        ctx.ipc("focus", &["toggle"])? == "true",
        "Could not focus semantic toggle",
    )?;
    let before = state(ctx)?["checked"].clone();
    ctx.key(&["-k", "space"])?;
    wait("physical toggle activation", || {
        Ok((state(ctx)?["checked"] != before).then_some(()))
    })?;
    need(
        state(ctx)?["thumb"] == if before == true { 2 } else { 16 },
        "Toggle thumb position wrong",
    )?;
    Ok(())
}
fn radio(ctx: &Context) -> Result<()> {
    need(
        ctx.ipc("focus", &["radio"])? == "true",
        "Could not focus semantic radio",
    )?;
    let before = state(ctx)?["active"].clone();
    ctx.key(&["-k", "Return"])?;
    wait("physical radio activation", || {
        Ok((state(ctx)?["active"] != before).then_some(()))
    })?;
    let label = if before == true {
        "Disconnected"
    } else {
        "Connected"
    };
    need(
        state(ctx)?["radioName"]
            .as_str()
            .is_some_and(|name| name.contains(label)),
        "Radio accessibility state wrong",
    )?;
    Ok(())
}
fn disable(ctx: &Context) -> Result<()> {
    ctx.ipc("availability", &["false"])?;
    wait("semantic unavailability", || {
        let row = state(ctx)?;
        Ok((row["unavailable"] == true
            && row["radioFocus"] == false
            && row["radioEnabled"] == false)
            .then_some(()))
    })?;
    Ok(())
}
fn keyboard_refusal(ctx: &Context) -> Result<Value> {
    let before = state(ctx)?["active"].clone();
    ctx.key(&["-k", "Return"])?;
    need(
        state(ctx)?["active"] == before
            && state(ctx)?["deleted"] == 0
            && state(ctx)?["radioName"]
                .as_str()
                .is_some_and(|name| name.contains("unavailable")),
        "Unavailable control accepted keyboard action",
    )?;
    ctx.key(&["-k", "Tab"])?;
    wait("Tab skips unavailable control", || {
        Ok((state(ctx)?["toggleFocus"] == true).then_some(()))
    })?;
    Ok(before)
}
fn radio_center(ctx: &Context) -> Result<(f64, f64)> {
    let node = find_node(&ctx.tree()?, |node| {
        node["name"] == "Private semantic states"
    })
    .ok_or("Missing semantic native window")?;
    let rect = &state(ctx)?["radioRect"];
    let x = number(&node["rect"]["x"])? as f64
        + number(&node["window_rect"]["x"])? as f64
        + rect["x"].as_f64().ok_or("Missing radio x")?
        + rect["width"].as_f64().ok_or("Missing radio width")? / 2.0;
    let y = number(&node["rect"]["y"])? as f64
        + number(&node["window_rect"]["y"])? as f64
        + rect["y"].as_f64().ok_or("Missing radio y")?
        + rect["height"].as_f64().ok_or("Missing radio height")? / 2.0;
    Ok((x, y))
}
fn pointer_refusal(ctx: &mut Context, before: Value) -> Result<()> {
    let (x, y) = radio_center(ctx)?;
    let receipts = state(ctx)?["pointerReceipts"]
        .as_array()
        .ok_or("Missing pointer receipts")?
        .len();
    ctx.move_pointer((x, y))?;
    ctx.press()?;
    ctx.release()?;
    wait("unavailable pointer refusal", || {
        Ok((state(ctx)?["pointerReceipts"]
            .as_array()
            .is_some_and(|rows| rows.len() == receipts + 1))
        .then_some(()))
    })?;
    need(
        state(ctx)?["active"] == before && state(ctx)?["deleted"] == 0,
        "Unavailable pointer action escaped",
    )?;
    ctx.ipc("availability", &["true"])?;
    Ok(())
}
pub(super) fn check_controls(ctx: &mut Context) -> Result<()> {
    severity(ctx)?;
    toggle(ctx)?;
    radio(ctx)?;
    disable(ctx)?;
    let before = keyboard_refusal(ctx)?;
    pointer_refusal(ctx, before)
}
