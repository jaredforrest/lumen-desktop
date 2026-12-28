use super::*;
pub(super) fn hud(ctx: &mut Context, label: &str) -> Result<()> {
    let before = format!("{label}-hud-before.png");
    let shown = format!("{label}-hud-shown.png");
    ctx.picture(&before)?;
    ctx.ipc("showHud", &["true"])?;
    let hud = ready(ctx, "HUD visible", |r| {
        r["hud"]["visible"] == true && r["hud"]["opacity"] == 1
    })?;
    ctx.picture(&shown)?;
    pixels::hud_pixels(ctx, &before, &shown, &hud["hud"])?;
    ctx.ipc("showHud", &["false"])?;
    ready(ctx, "HUD hidden", |r| r["hud"]["visible"] == false)?;
    Ok(())
}
pub(super) fn observe(
    ctx: &Context,
    connection: &Connection,
    reduced: bool,
) -> Result<(u32, Value, Value)> {
    ctx.ipc("beginTrace", &[])?;
    let notification_id = notify(&connection)?;
    let arrival = ready(ctx, "provider banner", |r| {
        r["notifications"]["banners"] == 1 && r["notifications"]["opacity"] == 1
    })?;
    let banner_trace = trace(ctx)?;
    need(banner_trace["overflow"] == false, "Banner trace overflow")?;
    let banner_intermediate = banner_trace["samples"]
        .as_array()
        .ok_or("Banner samples")?
        .iter()
        .any(|s| s["banner"].as_f64().is_some_and(|v| v > 0.001 && v < 0.999));
    need(
        banner_intermediate != reduced,
        format!("Banner motion mismatch {reduced}: {banner_trace}"),
    )?;
    Ok((notification_id, arrival, banner_trace))
}
pub(super) fn paint(ctx: &Context, label: &str, arrival: &Value) -> Result<()> {
    need(
        !arrival["notifications"]["summary"].is_null(),
        "Summary text absent",
    )?;
    wait("summary pixels", || {
        Ok(pixels::banner_painted(ctx, &arrival, &format!("{label}-banner.png"))?.then_some(()))
    })?;
    Ok(())
}
pub(super) fn dismiss(ctx: &mut Context, arrival: &Value, notification_id: u32) -> Result<()> {
    let notification = &arrival["notifications"];
    let dismiss = &notification["dismiss"]["rect"];
    let x = 1100. - n(&notification["width"]) - n(&notification["right"])
        + n(&dismiss["x"])
        + n(&dismiss["width"]) / 2.;
    let y = n(&notification["top"]) + n(&dismiss["y"]) + n(&dismiss["height"]) / 2.;
    ctx.move_pointer((x, y))?;
    ready(ctx, "dismiss hover", |r| {
        r["notifications"]["dismiss"]["visible"] == true
    })?;
    ctx.press()?;
    ctx.release()?;
    ready(ctx, "physical provider dismiss", |r| {
        r["notifications"]["visible"] == false
            && r["notifications"]["rows"]
                .as_array()
                .is_some_and(|rows| rows.iter().all(|v| v["id"] != notification_id))
    })?;
    Ok(())
}
