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
fn ink(histogram: &str, rgb: [u8; 3]) -> Result<usize> {
    let mut ink = 0usize;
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
                .all(|(i, n)| (n - rgb[i] as i32).abs() <= 2)
        {
            ink += count.trim().parse::<usize>()?
        }
    }
    Ok(ink)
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
    let ink = ink(&histogram, rgb)?;
    need(ink >= 4, format!("No actual {name} ink: {ink}"))?;
    Ok(json!({"conId":node["id"],"pid":pid,"box":[x,y,w,h],"inkPixels":ink}))
}
