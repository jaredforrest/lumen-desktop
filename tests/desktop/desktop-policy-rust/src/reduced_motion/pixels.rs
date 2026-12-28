use super::*;
pub(super) fn box_at(row: &Value) -> (i64, i64, i64, i64) {
    let x = n(&row["x"]).round() as i64;
    let y = n(&row["y"]).round() as i64;
    (
        x,
        y,
        x + n(&row["width"]).round() as i64,
        y + n(&row["height"]).round() as i64,
    )
}
pub(super) fn crop(ctx: &Context, file: &str, rect: (i64, i64, i64, i64)) -> Result<Vec<u8>> {
    let (x, y, r, b) = rect;
    let width = r - x;
    let height = b - y;
    need(width > 0 && height > 0, format!("Empty crop {rect:?}"))?;
    let mut decoder = png::Decoder::new(File::open(ctx.opt.output.join(file))?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer)?;
    need(
        x >= 0 && y >= 0 && r <= info.width as i64 && b <= info.height as i64,
        "Crop outside screenshot",
    )?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err(fail("Unsupported screenshot color type")),
    };
    let mut output = Vec::with_capacity((width * height * 3) as usize);
    for row in y..b {
        for col in x..r {
            let offset = (row as usize * info.width as usize + col as usize) * channels;
            output.extend_from_slice(&buffer[offset..offset + 3]);
        }
    }
    Ok(output)
}
pub(super) fn hud_pixels(ctx: &Context, before: &str, after: &str, row: &Value) -> Result<()> {
    let width = n(&row["width"]);
    let height = n(&row["height"]);
    let bottom = n(&row["bottom"]);
    let rect = (
        ((1100. - width) / 2.).round() as i64,
        (800. - bottom - height).round() as i64,
        ((1100. + width) / 2.).round() as i64,
        (800. - bottom).round() as i64,
    );
    need(
        crop(ctx, before, rect)? != crop(ctx, after, rect)?,
        "Actual HUD must paint",
    )
}
pub(super) fn rgb(text: &str) -> Result<[i32; 3]> {
    let clean = text.trim_start_matches('#');
    need(clean.len() >= 6, format!("Invalid color {text}"))?;
    let clean = if clean.len() == 8 { &clean[2..] } else { clean };
    Ok([
        i32::from_str_radix(&clean[0..2], 16)?,
        i32::from_str_radix(&clean[2..4], 16)?,
        i32::from_str_radix(&clean[4..6], 16)?,
    ])
}
pub(super) fn banner_painted(ctx: &Context, arrival: &Value, name: &str) -> Result<bool> {
    ctx.picture(name)?;
    let banner = &arrival["notifications"];
    let rect = &banner["summary"]["rect"];
    let origin_x = 1100. - n(&banner["width"]) - n(&banner["right"]);
    let origin_y = n(&banner["top"]);
    let (x, y, r, b) = box_at(rect);
    let bytes = crop(
        ctx,
        name,
        (
            (origin_x + x as f64).round() as i64,
            (origin_y + y as f64).round() as i64,
            (origin_x + r as f64).round() as i64,
            (origin_y + b as f64).round() as i64,
        ),
    )?;
    let color = rgb(banner["summary"]["color"].as_str().ok_or("Summary color")?)?;
    Ok(bytes
        .chunks_exact(3)
        .filter(|pixel| {
            pixel
                .iter()
                .enumerate()
                .all(|(i, v)| (*v as i32 - color[i]).abs() <= 2)
        })
        .count()
        >= 4)
}
