use super::*;
fn bounds(row: &Value, target: &Value) -> Result<()> {
    need(
        target["pixelSize"] == 20,
        format!("Calendar action text scale: {row}"),
    )?;
    let rect = &target["rect"];
    let x = rect["x"].as_f64().ok_or("Missing Calendar action x")?;
    let y = rect["y"].as_f64().ok_or("Missing Calendar action y")?;
    let width = rect["width"]
        .as_f64()
        .ok_or("Missing Calendar action width")?;
    let height = rect["height"]
        .as_f64()
        .ok_or("Missing Calendar action height")?;
    need(
        x >= 0.0
            && y >= 0.0
            && x + width <= row["width"].as_f64().ok_or("Missing Calendar width")? + 1.0
            && y + height <= row["height"].as_f64().ok_or("Missing Calendar height")? + 1.0,
        format!("Calendar action outside owner: {row}"),
    )?;
    Ok(())
}
fn crop(node: &Value, target: &Value) -> Result<(i64, i64, i64, i64)> {
    let origin_x = number(&node["rect"]["x"])? + number(&node["window_rect"]["x"])?;
    let origin_y = number(&node["rect"]["y"])? + number(&node["window_rect"]["y"])?;
    let text = &target["textRect"];
    let crop_x = origin_x + text["x"].as_f64().ok_or("Missing text x")?.round() as i64;
    let crop_y = origin_y + text["y"].as_f64().ok_or("Missing text y")?.round() as i64;
    let crop_width = text["width"].as_f64().ok_or("Missing text width")?.round() as i64;
    let crop_height = text["height"]
        .as_f64()
        .ok_or("Missing text height")?
        .round() as i64;
    need(
        crop_width > 0 && crop_height > 0,
        "Empty Calendar action text crop",
    )?;
    Ok((crop_x, crop_y, crop_width, crop_height))
}
fn ink(histogram: &str, rgb: [u8; 3]) -> Result<usize> {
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
                .all(|(index, value)| (value - rgb[index] as i32).abs() <= 2)
        {
            pixels += count.trim().parse::<usize>()?;
        }
    }
    Ok(pixels)
}
pub(super) fn paint(ctx: &Context, shell_pid: u32, name: &str) -> Result<Value> {
    let row = state(ctx)?;
    let target = &row["target"];
    bounds(&row, target)?;
    let node = find_node(&ctx.tree()?, |node| {
        node["pid"] == shell_pid && node["name"] == "Calendar"
    })
    .ok_or("Calendar compositor node missing")?;
    let (crop_x, crop_y, crop_width, crop_height) = crop(&node, target)?;
    let capture = ctx.opt.output.join(format!("{name}.png"));
    ctx.call("grim", &["-o", "HEADLESS-1", &path(&capture)])?;
    let rgb = text_color(target)?;
    let histogram = ctx.call(
        "magick",
        &[
            &path(&capture),
            "-crop",
            &format!("{crop_width}x{crop_height}+{crop_x}+{crop_y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let pixels = ink(&histogram, rgb)?;
    need(
        pixels >= 4,
        format!("Calendar action label absent from compositor frame {name}: {pixels}"),
    )?;
    Ok(
        json!({"pid":shell_pid,"conId":node["id"],"textBox":[crop_x,crop_y,crop_width,crop_height],"inkPixels":pixels,
                "capture":capture}),
    )
}

fn text_color(target: &Value) -> Result<[u8; 3]> {
    let color = target["color"]
        .as_str()
        .ok_or("Missing Calendar text color")?;
    need(
        color.len() == 7 && color.starts_with('#'),
        "Invalid Calendar text color",
    )?;
    let rgb = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    Ok(rgb)
}
