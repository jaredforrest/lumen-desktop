use super::*;
pub(super) fn rgb(color: &str) -> Result<[i64; 3]> {
    if let Some(hex) = color.strip_prefix('#') {
        need(hex.len() >= 6, format!("Short color {color}"))?;
        return Ok([0, 2, 4]
            .map(|offset| i64::from(u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap())));
    }
    let data = color
        .strip_prefix("srgb(")
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(|| fail(format!("Unknown pixel color {color}")))?;
    let components = data
        .split(',')
        .map(|value| value.parse::<i64>())
        .collect::<std::result::Result<Vec<_>, _>>()?;
    need(components.len() == 3, format!("Bad pixel {color}"))?;
    Ok([components[0], components[1], components[2]])
}
pub(super) fn pixel(ctx: &Context, capture: &Path, x: i64, y: i64) -> Result<[i64; 3]> {
    rgb(&ctx.call(
        "magick",
        &[
            &path(capture),
            "-format",
            &format!("%[pixel:p{{{x},{y}}}]"),
            "info:",
        ],
    )?)
}
pub(super) fn matching_pixels(
    ctx: &Context,
    capture: &Path,
    bounds: &Value,
    (origin_x, origin_y): (i64, i64),
    color: &str,
) -> Result<u64> {
    let x = origin_x + bounds["x"].as_f64().ok_or("Text x missing")?.round() as i64;
    let y = origin_y + bounds["y"].as_f64().ok_or("Text y missing")?.round() as i64;
    let width = bounds["width"]
        .as_f64()
        .ok_or("Text width missing")?
        .round() as i64;
    let height = bounds["height"]
        .as_f64()
        .ok_or("Text height missing")?
        .round() as i64;
    need(width > 0 && height > 0, "Primary text has empty bounds")?;
    let lines = ctx.call(
        "magick",
        &[
            &path(capture),
            "-crop",
            &format!("{width}x{height}+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let expected = rgb(color)?;
    let mut count = 0;
    for line in lines.lines() {
        let Some((amount, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(hex) = rest.split_whitespace().find(|part| part.starts_with('#')) else {
            continue;
        };
        let actual = rgb(hex)?;
        if expected
            .iter()
            .zip(actual)
            .all(|(left, right)| (*left - right).abs() <= 2)
        {
            count += amount.trim().parse::<u64>()?;
        }
    }
    Ok(count)
}
