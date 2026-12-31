use super::*;
fn rgb(hex: &str) -> Result<[u8; 3]> {
    ensure(
        hex.len() == 7 && hex.starts_with('#'),
        format!("Invalid palette color {hex}"),
    )?;
    Ok([
        u8::from_str_radix(&hex[1..3], 16)?,
        u8::from_str_radix(&hex[3..5], 16)?,
        u8::from_str_radix(&hex[5..7], 16)?,
    ])
}
fn linear(value: u8) -> f64 {
    let x = value as f64 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn lightness(color: [u8; 3]) -> f64 {
    linear(color[0]) * 0.2126 + linear(color[1]) * 0.7152 + linear(color[2]) * 0.0722
}

pub(super) fn paint(
    f: &Session,
    path: &Path,
    name: &str,
    mode: &str,
    current: &Value,
    palette: &Value,
) -> Result<Option<Value>> {
    f.capture(path, &[])?;
    let image = Raster::read(path)?;
    let crop = crop(&image, path, &current["window"])?;
    let points = sample(&image, name, current, palette, mode)?;
    let color = &current["material"];
    let matches = points
        .iter()
        .filter(|v| v["error"].as_i64().unwrap_or(100) <= 3)
        .count();
    let (text_pixels, minimum) = contrast(&points, name, palette, mode, &crop)?;
    let diagnostics = json!({"points":points,"matches":matches,"textPixels":text_pixels,"material":color,
            "minimumTextContrast":minimum});
    fs::write(
        f.out.join("last-paint.json"),
        serde_json::to_string_pretty(&diagnostics)?,
    )?;
    if (matches as f64) < (points.len() as f64) * 0.9 || (name != "dock" && text_pixels < 10) {
        return Ok(None);
    }
    if name != "dock" {
        ensure(
            minimum >= 4.5,
            format!("{name} foreground contrast {minimum}"),
        )?;
    }
    ensure(
        crop.deviation().into_iter().fold(0.0, f64::max) > 2.0,
        format!("{name} unpainted interior"),
    )?;
    Ok(Some(diagnostics))
}
fn crop(image: &Raster, path: &Path, window: &Value) -> Result<Raster> {
    let (x, y, w, h) = (
        round(number(window, "x")?),
        round(number(window, "y")?),
        round(number(window, "width")?),
        round(number(window, "height")?),
    );
    let crop = image.crop(x, y, x + w, y + h);
    crop.save(&path.with_file_name(format!(
        "{}-content.png",
        path.file_stem().unwrap().to_string_lossy()
    )))?;
    Ok(crop)
}
fn sample(
    image: &Raster,
    name: &str,
    current: &Value,
    palette: &Value,
    mode: &str,
) -> Result<Vec<Value>> {
    let window = &current["window"];
    let color = &current["material"];
    let alpha = number(color, "a")?;
    let channels = [
        number(color, "r")? * 255.0,
        number(color, "g")? * 255.0,
        number(color, "b")? * 255.0,
    ];
    let mut points = Vec::new();
    for dx in (-32..=32).step_by(4) {
        let (px, py) = position(window, name, dx)?;
        let under = if name == "remote" {
            rgb(palette[mode]["background"]
                .as_str()
                .ok_or("Missing palette background")?)?
        } else if (px.div_euclid(32) + py.div_euclid(32)) % 2 != 0 {
            [224, 32, 160]
        } else {
            [16, 208, 224]
        };
        let expected =
            [0, 1, 2].map(|i| round(channels[i] * alpha + under[i] as f64 * (1.0 - alpha)) as u8);
        let actual = image.pixel(px, py);
        let error = (0..3)
            .map(|i| (actual[i] as i64 - expected[i] as i64).abs())
            .max()
            .unwrap_or(0);
        points.push(json!({"x":px,"y":py,"actual":actual,"expected":expected,"error":error}));
    }
    Ok(points)
}
fn position(window: &Value, name: &str, dx: i32) -> Result<(i64, i64)> {
    let px = round(
        number(window, "x")?
            + if name == "remote" {
                75.0
            } else {
                number(window, "width")? / 2.0
            }
            + dx as f64,
    );
    let py = round(
        number(window, "y")?
            + if name == "dock" {
                number(window, "height")? - 4.0
            } else {
                8.0
            },
    );
    Ok((px, py))
}
fn contrast(
    points: &[Value],
    name: &str,
    palette: &Value,
    mode: &str,
    crop: &Raster,
) -> Result<(usize, f64)> {
    let foreground = rgb(palette[mode]["text"]
        .as_str()
        .ok_or("Missing palette text")?)?;
    let text_pixels = if name == "dock" {
        0
    } else {
        crop.each()
            .filter(|c| (0..3).all(|i| (c[i] as i64 - foreground[i] as i64).abs() <= 3))
            .count()
    };
    let ink = lightness(foreground);
    let contrasts = points
        .iter()
        .map(|p| {
            let a = p["actual"].as_array().unwrap();
            let color = [
                a[0].as_u64().unwrap() as u8,
                a[1].as_u64().unwrap() as u8,
                a[2].as_u64().unwrap() as u8,
            ];
            let bg = lightness(color);
            (ink.max(bg) + 0.05) / (ink.min(bg) + 0.05)
        })
        .collect::<Vec<_>>();
    let minimum = contrasts.iter().copied().fold(f64::INFINITY, f64::min);
    Ok((text_pixels, minimum))
}
