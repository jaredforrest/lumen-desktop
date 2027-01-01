use super::*;
fn start(ctx: &Context, k: &mut Keyboard, mode: &str) -> Result<Value> {
    configure(ctx, mode, "1.5")?;
    open(ctx, "launcher")?;
    ctx.ipc("openFiles", &[])?;
    ctx.ipc("longPreview", &[])?;
    type_query(ctx, k, "private", 1)?;
    focus(ctx, "Search result preview")?;
    k.key("Home")?;
    ready(ctx, |r| r["control"]["contentY"] == 0, "preview Home")?;
    let initial = state(ctx)?;
    need(
        initial["control"]["contentHeight"].as_f64().unwrap_or(0.) > 1000.,
        "Long preview content missing",
    )?;
    Ok(initial)
}
fn scroll(ctx: &Context, k: &mut Keyboard) -> Result<(Value, Value, Value)> {
    k.key("Down")?;
    let arrow = ready(
        ctx,
        |r| r["control"]["contentY"].as_f64().unwrap_or(0.) > 0.,
        "preview Down",
    )?;
    k.key("PageDown")?;
    let page = ready(
        ctx,
        |r| {
            r["control"]["contentY"].as_f64().unwrap_or(0.)
                > arrow["control"]["contentY"]
                    .as_f64()
                    .unwrap_or(f64::INFINITY)
        },
        "preview PageDown",
    )?;
    k.key("End")?;
    let end = ready(
        ctx,
        |r| {
            let c = &r["control"];
            c["contentY"].as_f64().is_some_and(|y| {
                y >= c["contentHeight"].as_f64().unwrap_or(f64::INFINITY)
                    - c["rect"]["height"].as_f64().unwrap_or(0.)
                    - 1.
            })
        },
        "preview End",
    )?;
    Ok((arrow, page, end))
}
fn final_line(end: &Value) -> Result<(&Value, f64)> {
    let body = end["texts"]
        .as_array()
        .ok_or("Long preview text")?
        .iter()
        .find(|r| {
            r["text"]
                .as_str()
                .is_some_and(|s| s.ends_with("FINAL PRIVATE PREVIEW LINE"))
        })
        .ok_or("Final preview text missing")?;
    let bottom = end["body"]["y"].as_f64().ok_or("Preview body y")?
        + body["rect"]["y"].as_f64().ok_or("Preview text y")?
        + body["rect"]["height"]
            .as_f64()
            .ok_or("Preview text height")?;
    let viewport = &end["control"]["rect"];
    need(
        bottom >= viewport["y"].as_f64().unwrap_or(f64::INFINITY)
            && bottom
                <= viewport["y"].as_f64().unwrap_or(0.) + viewport["height"].as_f64().unwrap_or(0.)
            && body["height"].as_f64().unwrap_or(0.) > 1000.,
        "Long preview final line not in viewport",
    )?;
    Ok((body, bottom))
}
fn capture(ctx: &Context, mode: &str, end: &Value) -> Result<usize> {
    let (body, bottom) = final_line(end)?;
    ctx.picture(&format!("{mode}-long-end.png"))?;
    let x = (end["body"]["x"].as_f64().unwrap_or(0.) + body["rect"]["x"].as_f64().unwrap_or(0.))
        .round() as i64;
    let width = body["width"].as_f64().unwrap_or(0.).round() as i64;
    let y = (bottom - 24.).round() as i64;
    need(width > 0 && y >= 0, "Invalid final line crop")?;
    let color = body["color"].as_str().ok_or("Preview color")?;
    let rgb = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    let histogram = ctx.call(
        "magick",
        &[
            &path(&ctx.opt.output.join(format!("{mode}-long-end.png"))),
            "-crop",
            &format!("{width}x24+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let pixels = crate::histogram::ink(&histogram, rgb, 32)?;
    need(
        pixels >= 4 && (pixels as i64) < width * 24 * 6 / 10,
        "Final preview text has no bounded ink",
    )?;
    Ok(pixels)
}
fn activate(ctx: &Context, k: &mut Keyboard, end: &Value) -> Result<()> {
    k.key("PageUp")?;
    ready(
        ctx,
        |r| {
            r["control"]["contentY"].as_f64().unwrap_or(f64::INFINITY)
                < end["control"]["contentY"].as_f64().unwrap_or(0.)
        },
        "preview PageUp",
    )?;
    k.key("End")?;
    ready(
        ctx,
        |r| {
            r["control"]["contentY"].as_f64().unwrap_or(0.)
                >= end["control"]["contentY"].as_f64().unwrap_or(f64::INFINITY) - 1.
        },
        "preview End restored",
    )?;
    k.key("Tab")?;
    ready(
        ctx,
        |r| {
            r["focus"].as_array().is_some_and(|v| {
                v.iter()
                    .any(|x| x.as_str().is_some_and(|s| s.contains("Open")))
            })
        },
        "preview Open Tab",
    )?;
    k.key("Tab")?;
    ready(
        ctx,
        |r| {
            r["focus"].as_array().is_some_and(|v| {
                v.iter()
                    .any(|x| x.as_str().is_some_and(|s| s.contains("Show Folder")))
            })
        },
        "preview Show Folder Tab",
    )?;
    k.key("Return")?;
    action(
        ctx,
        json!([{"path":"/home/fixture/document.txt","parent":true,"token":"private-token","browse":true}]),
    )?;
    Ok(())
}
fn wheel(ctx: &mut Context, k: &mut Keyboard) -> Result<Value> {
    open(ctx, "launcher")?;
    ctx.ipc("openFiles", &[])?;
    ctx.ipc("longPreview", &[])?;
    type_query(ctx, k, "private", 1)?;
    let row = focus(ctx, "Search result preview")?;
    k.key("Home")?;
    ready(
        ctx,
        |r| r["control"]["contentY"] == 0,
        "preview wheel start",
    )?;
    ctx.move_pointer(target_point(&row)?)?;
    ctx.pointer_command("w 1")?;
    let wheel = ready(
        ctx,
        |r| r["control"]["contentY"].as_f64().unwrap_or(0.) > 0.,
        "preview physical wheel",
    )?;
    k.key("Escape")?;
    ready(ctx, |r| r["visible"] == false, "long preview Escape")?;
    Ok(wheel)
}
pub(super) fn long_preview(ctx: &mut Context, k: &mut Keyboard, mode: &str) -> Result<Value> {
    let initial = start(ctx, k, mode)?;
    let (arrow, page, end) = scroll(ctx, k)?;
    let pixels = capture(ctx, mode, &end)?;
    activate(ctx, k, &end)?;
    let wheel = wheel(ctx, k)?;
    Ok(
        json!({"mode":mode,"case":"long-preview-keyboard-and-wheel","initial":initial,"arrow":arrow,"page":page,
                "end":end,"wheel":wheel,"finalInkPixels":pixels}),
    )
}
