use super::*;
fn crop(node: &Value, rect: &Value) -> Result<(i64, i64, i64, i64)> {
    let x = number(&node["rect"]["x"])?
        + number(&node["window_rect"]["x"])?
        + rect["x"].as_f64().ok_or("Paint x")?.round() as i64;
    let y = number(&node["rect"]["y"])?
        + number(&node["window_rect"]["y"])?
        + rect["y"].as_f64().ok_or("Paint y")?.round() as i64;
    let w = rect["width"].as_f64().ok_or("Paint width")?.round() as i64;
    let h = rect["height"].as_f64().ok_or("Paint height")?.round() as i64;
    need(w > 0 && h > 0, "Empty paint target")?;
    Ok((x, y, w, h))
}
pub(super) fn paint(
    ctx: &Context,
    pid: u32,
    title: &str,
    subject: &Value,
    name: &str,
) -> Result<Value> {
    let rect = &subject["rect"];
    let node = find_node(&ctx.tree()?, |row| {
        row["pid"] == pid && row["name"] == title
    })
    .ok_or_else(|| fail(format!("Missing native {title} window")))?;
    let (x, y, w, h) = crop(&node, rect)?;
    let color = subject["color"].as_str().ok_or("Missing paint color")?;
    need(
        color.len() == 7 && color.starts_with('#'),
        "Invalid paint color",
    )?;
    let rgb = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    let file = ctx.opt.output.join(format!("{name}.png"));
    ctx.call("grim", &["-o", "HEADLESS-1", &path(&file)])?;
    let histogram = ctx.call(
        "magick",
        &[
            &path(&file),
            "-crop",
            &format!("{w}x{h}+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let ink = crate::histogram::ink(&histogram, rgb, 2)?;
    need(ink >= 4, format!("No actual {name} ink: {ink}"))?;
    Ok(json!({"conId":node["id"],"pid":pid,"box":[x,y,w,h],"inkPixels":ink}))
}
