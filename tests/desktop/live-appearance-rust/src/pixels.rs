use super::*;
fn rgb(value: &Value) -> Result<[u8; 3]> {
    let text = value.as_str().ok_or("Palette color is not a string")?;
    require(
        text.len() == 7 && text.starts_with('#'),
        format!("Invalid palette color: {text}"),
    )?;
    Ok([
        u8::from_str_radix(&text[1..3], 16)?,
        u8::from_str_radix(&text[3..5], 16)?,
        u8::from_str_radix(&text[5..7], 16)?,
    ])
}
pub(super) fn pixel_set(palette: &Value) -> Result<HashSet<[u8; 3]>> {
    ["background", "surface", "field", "hover"]
        .into_iter()
        .map(|key| rgb(&palette[key]))
        .collect()
}
pub(super) fn screenshot_fractions(
    path: &Path,
    rect: &Value,
    expected: &HashSet<[u8; 3]>,
    old: &HashSet<[u8; 3]>,
) -> Result<(f64, f64)> {
    let decoder = png::Decoder::new(File::open(path)?);
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut bytes)?;
    require(
        frame.bit_depth == png::BitDepth::Eight,
        "Expected 8-bit PNG",
    )?;
    let channels = match frame.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(fail(format!("Unsupported PNG color type: {other:?}"))),
    };
    let (x0, y0, x1, y1) = crop(rect, &frame)?;
    let mut fresh = 0u64;
    let mut stale = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = (y as usize * frame.width as usize + x as usize) * channels;
            let color = [bytes[index], bytes[index + 1], bytes[index + 2]];
            if expected.contains(&color) {
                fresh += 1;
            }
            if old.contains(&color) {
                stale += 1;
            }
        }
    }
    let total = ((x1 - x0) * (y1 - y0)) as f64;
    Ok((fresh as f64 / total, stale as f64 / total))
}

fn crop(rect: &Value, frame: &png::OutputInfo) -> Result<(i64, i64, i64, i64)> {
    let x0 = number(rect, "x")? + 10;
    let y0 = number(rect, "y")? + 10;
    let x1 = number(rect, "x")? + number(rect, "width")? - 10;
    let y1 = number(rect, "y")? + number(rect, "height")? - 10;
    require(
        x0 >= 0
            && y0 >= 0
            && x1 <= frame.width as i64
            && y1 <= frame.height as i64
            && x1 > x0
            && y1 > y0,
        "Window crop outside screenshot",
    )?;
    Ok((x0, y0, x1, y1))
}
