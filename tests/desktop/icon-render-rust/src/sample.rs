use super::*;
pub(super) fn variant_sample(
    desired: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    image: &Image,
) -> Result<Option<([i32; 3], [i32; 3])>> {
    let (svg, rect) = read_svg(&desired)?;
    let view = view_box(&svg)?;
    let fill = rgb(&attr(&rect, "fill")?)?;
    let rx = attr(&rect, "x")?.parse::<f64>()?;
    let ry = attr(&rect, "y")?.parse::<f64>()?;
    let rw = attr(&rect, "width")?.parse::<f64>()?;
    let rh = attr(&rect, "height")?.parse::<f64>()?;
    let sx = (rx + rw * 0.1) / view[2];
    let sy = (ry + rh * 0.5) / view[3];
    Ok(Some((
        image.pixel((x + w * sx).round() as i32, (y + h * sy).round() as i32)?,
        fill,
    )))
}
fn read_svg(desired: &str) -> Result<(String, String)> {
    let path = Path::new(desired.strip_prefix("file://").unwrap_or(desired));
    let svg = text(path)?;
    let rect = Regex::new(r#"<rect\b[^>]*>"#)?
        .find(&svg)
        .ok_or("SVG rect")?
        .as_str()
        .to_string();
    Ok((svg, rect))
}
fn attr(source: &str, key: &str) -> Result<String> {
    let re = Regex::new(&format!(r#"\b{}="([^"]+)""#, regex::escape(key)))?;
    Ok(re.captures(source).ok_or("SVG attribute")?[1].to_string())
}
fn view_box(svg: &str) -> Result<Vec<f64>> {
    let view = attr(&svg, "viewBox")?
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(view)
}
