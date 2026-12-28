use super::*;
pub(super) fn hovered(f: &Fixture, id: i64) -> Result<bool> {
    let layout: Value = serde_json::from_str(&globalmenu(f, "layout", &[])?)?;
    Ok(layout.as_array().is_some_and(|cards| {
        cards.iter().any(|card| {
            card["rows"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|row| row["id"] == id && row["hover"] == true)
            })
        })
    }))
}
pub(super) fn painted_cards(f: &Fixture) -> Result<bool> {
    let layout: Value = serde_json::from_str(&globalmenu(f, "layout", &[])?)?;
    let (pixels, info, channels) = capture(f)?;
    let cards = layout.as_array().ok_or("No menu cards")?;
    if cards.len() != 2 {
        return Ok(false);
    }
    for card in cards {
        if !painted(card, &pixels, &info, channels)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn capture(f: &Fixture) -> Result<(Vec<u8>, png::OutputInfo, usize)> {
    let target = f.options.output.join("nested-menu.png");
    f.call("grim", &[target.to_str().ok_or("Capture path UTF-8")?])?;
    let file = fs::File::open(&target)?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels)?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        _ => return Err(fail("Unexpected PNG color type")),
    };
    Ok((pixels, info, channels))
}
fn painted(card: &Value, pixels: &[u8], info: &png::OutputInfo, channels: usize) -> Result<bool> {
    let coordinate = |name: &str| -> Result<i64> {
        Ok(card[name]
            .as_f64()
            .ok_or_else(|| fail(format!("Missing card {name}")))?
            .round() as i64)
    };
    let x = coordinate("x")?;
    let y = coordinate("y")?;
    let right = coordinate("x")? + coordinate("width")?;
    let bottom = coordinate("y")? + coordinate("height")?;
    if !valid(x, y, right, bottom, info) {
        return Ok(false);
    }
    let mut count = 0f64;
    let mut sum = [0f64; 3];
    let mut sum_square = [0f64; 3];
    for row in y..bottom {
        for column in x..right {
            let offset = (row as usize * info.width as usize + column as usize) * channels;
            for color in 0..3 {
                let channel = if channels < 3 { 0 } else { color };
                let value = pixels[offset + channel] as f64;
                sum[color] += value;
                sum_square[color] += value * value;
            }
            count += 1.;
        }
    }
    let spread = (0..3)
        .map(|color| {
            (sum_square[color] / count - (sum[color] / count).powi(2))
                .max(0.)
                .sqrt()
        })
        .fold(0f64, f64::max);
    if spread <= 8. {
        return Ok(false);
    }
    Ok(true)
}
fn valid(x: i64, y: i64, right: i64, bottom: i64, info: &png::OutputInfo) -> bool {
    !(x < 0
        || y < 0
        || right > info.width as i64
        || bottom > info.height as i64
        || right <= x
        || bottom <= y)
}
