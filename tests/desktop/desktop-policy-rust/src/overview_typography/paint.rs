use super::*;
fn count_ink(histogram: &str, rgb: [u8; 3]) -> Result<usize> {
    let mut pixels = 0usize;
    for line in histogram.lines() {
        let Some((count, rest)) = line.trim().split_once(':') else {
            continue;
        };
        let Some((_, tuple)) = rest.split_once('(') else {
            continue;
        };
        let Some((tuple, _)) = tuple.split_once(')') else {
            continue;
        };
        let channels = tuple
            .split(',')
            .take(3)
            .map(|part| part.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if channels.len() == 3
            && channels
                .iter()
                .enumerate()
                .all(|(index, value)| (value - rgb[index] as i32).abs() <= 32)
        {
            pixels += count.trim().parse::<usize>()?;
        }
    }
    Ok(pixels)
}
fn color(text: &Value) -> Result<[u8; 3]> {
    let color = text["color"]
        .as_str()
        .ok_or("Missing Overview text color")?;
    need(
        color.starts_with('#') && color.len() == 7,
        "Invalid Overview text color",
    )?;
    let rgb = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    Ok(rgb)
}
fn crop(ctx: &Context, shell_pid: u32, text: &Value) -> Result<(i64, i64, i64, i64)> {
    let node = find_node(&ctx.tree()?, |node| {
        node["pid"] == shell_pid && node["name"] == "Window Overview"
    })
    .ok_or("Overview compositor node missing")?;
    let ox = number(&node["rect"]["x"])?;
    let oy = number(&node["rect"]["y"])?;
    let rect = &text["rect"];
    let x = ox + rect["x"].as_f64().ok_or("Missing Overview text x")?.round() as i64;
    let y = oy + rect["y"].as_f64().ok_or("Missing Overview text y")?.round() as i64;
    let width = rect["width"]
        .as_f64()
        .ok_or("Missing Overview text width")?
        .round() as i64;
    let height = rect["height"]
        .as_f64()
        .ok_or("Missing Overview text height")?
        .round() as i64;
    need(width > 0 && height > 0, "Empty Overview text crop")?;
    Ok((x, y, width, height))
}
pub(super) fn painted(ctx: &Context, shell_pid: u32, name: &str) -> Result<Value> {
    let row = state(ctx)?;
    revealed(&row)?;
    let text = &row["text"];
    need(
        text["resolvedFamily"]
            .as_str()
            .is_some_and(|v| !v.is_empty()),
        "Overview resolved font missing",
    )?;
    let (x, y, width, height) = crop(ctx, shell_pid, text)?;
    let capture = ctx.opt.output.join(format!("{name}.png"));
    ctx.call("grim", &[&path(&capture)])?;
    let rgb = color(text)?;
    let histogram = ctx.call(
        "magick",
        &[
            &path(&capture),
            "-crop",
            &format!("{width}x{height}+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let pixels = count_ink(&histogram, rgb)?;
    need(
        pixels >= 4 && (pixels as f64) < (width * height) as f64 * 0.6,
        format!("Overview focused text not painted: {name} {pixels}"),
    )?;
    Ok(json!({"state":row,"capture":capture,"inkPixels":pixels}))
}
