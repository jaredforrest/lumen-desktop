use super::*;
fn capacity(row: &Value, baseline: &Value, palette: &Value) -> Result<()> {
    let prior = baseline["captionMetrics"]
        .as_array()
        .ok_or("Default caption metrics")?
        .iter()
        .find(|v| v["text"] == row["text"])
        .ok_or("Caption changed identity")?;
    let width = row["width"].as_f64().ok_or("Scaled caption width")?;
    let natural = row["naturalWidth"]
        .as_f64()
        .ok_or("Scaled natural caption")?;
    let baseline_width = prior["width"].as_f64().ok_or("Default caption width")?;
    let baseline_natural = prior["naturalWidth"]
        .as_f64()
        .ok_or("Default natural caption")?;
    need(
        natural > 0.
            && baseline_natural > 0.
            && (width + 1.) / natural >= baseline_width / baseline_natural
            && row["resolvedFamily"] == palette["font"],
        format!("Switcher caption lost capacity: {row} {prior}"),
    )?;
    Ok(())
}
fn scale_captions(
    ctx: &Context,
    (mode, small): (&str, bool),
    scale: &str,
    baseline: &Value,
    palette: &Value,
) -> Result<()> {
    configure(ctx, mode, scale)?;
    let expected = (12. * scale.parse::<f64>()?).round() as i64;
    ready(
        ctx,
        |r| {
            r["captionSize"]
                .as_array()
                .is_some_and(|v| !v.is_empty() && v.iter().all(|n| n == expected))
        },
        "scaled switcher captions",
    )?;
    let enlarged = state(ctx)?;
    need(
        enlarged["iconSizes"].as_array().is_some_and(|v| {
            !v.is_empty() && v.iter().all(|r| r["width"] == 66 && r["height"] == 66)
        }),
        "Switcher icons scaled unexpectedly",
    )?;
    for row in enlarged["captionMetrics"]
        .as_array()
        .ok_or("Scaled caption metrics")?
    {
        capacity(row, baseline, palette)?;
    }
    let _ = painted(ctx, &format!("{mode}-{small}-switcher-{scale}"), false)?;
    Ok(())
}
fn baseline(ctx: &Context, mode: &str, palette: &Value) -> Result<Value> {
    ctx.ipc("resetEntries", &[])?;
    configure(ctx, mode, "1")?;
    open(ctx, "switcher")?;
    ready(
        ctx,
        |r| {
            r["captionSize"]
                .as_array()
                .is_some_and(|v| !v.is_empty() && v.iter().all(|n| n == 12))
        },
        "switcher default captions",
    )?;
    let baseline = state(ctx)?;
    need(
        baseline["tileWidth"] == 104
            && baseline["captionMetrics"]
                .as_array()
                .is_some_and(|v| v.iter().all(|r| r["resolvedFamily"] == palette["font"])),
        "Switcher default text metrics",
    )?;
    Ok(baseline)
}
fn choose(ctx: &Context, keyboard: &mut Keyboard) -> Result<()> {
    keyboard.key("Right")?;
    ready(ctx, |r| r["selected"] == 1, "switcher selection")?;
    keyboard.key("Escape")?;
    ready(
        ctx,
        |r| r["visible"] == false && r["actions"].as_array().is_some_and(Vec::is_empty),
        "switcher Escape",
    )?;
    open(ctx, "switcher")?;
    keyboard.key("Right")?;
    ready(ctx, |r| r["selected"] == 1, "switcher second selection")?;
    keyboard.key("Return")?;
    action(ctx, json!(["fixture.second"]))?;
    Ok(())
}
pub(super) fn check(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
    palette: &Value,
) -> Result<Value> {
    let baseline = baseline(ctx, mode, palette)?;
    let default_paint = painted(ctx, &format!("{mode}-{small}-switcher-default"), false)?;
    for scale in ["1.15", "1.3", "1.5"] {
        scale_captions(ctx, (mode, small), scale, &baseline, palette)?;
    }
    choose(ctx, keyboard)?;
    Ok(
        json!({"mode":mode,"small":small,"case":"switcher-selection-cancel-commit","baseline":baseline,
                "paint":default_paint}),
    )
}
pub(super) fn narrow(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    mode: &str,
    small: bool,
) -> Result<Value> {
    ctx.ipc("manySwitcher", &[])?;
    ready(
        ctx,
        |r| r["visible"] == true && r["selected"] == 0,
        "many switcher windows",
    )?;
    for i in 1..8 {
        keyboard.key("Right")?;
        ready(ctx, |r| r["selected"] == i, "narrow switcher selection")?;
    }
    let row = state(ctx)?;
    need(
        row["tileWidth"].as_i64().unwrap_or(0) >= 156 && row["switcherLabel"] == "Application 8",
        "Narrow switcher layout",
    )?;
    let ink = painted(ctx, &format!("{mode}-many-switcher"), true)?;
    keyboard.key("Return")?;
    action(ctx, json!(["fixture.7"]))?;
    Ok(json!({"mode":mode,"small":small,"case":"narrow-horizontal-switcher-selection","paint":ink}))
}
