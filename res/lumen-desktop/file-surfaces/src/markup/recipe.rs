use super::{Rgba, Unavailable, Value, unavailable};
const MAX_STROKES: usize = 512;
const MAX_POINTS: usize = 8192;
#[derive(Clone)]
pub(super) struct Stroke {
    pub(super) tool: Tool,
    pub(super) color: Rgba<u8>,
    pub(super) width: f64,
    pub(super) points: Vec<(f64, f64)>,
}
#[derive(Clone, Copy)]
pub(super) enum Tool {
    Pen,
    Rectangle,
}
fn number(value: &Value) -> Option<f64> {
    if value.is_boolean() {
        None
    } else {
        value.as_f64().filter(|value| value.is_finite())
    }
}
fn parse_style(stroke: &Value) -> Result<(Tool, Rgba<u8>, f64), Unavailable> {
    let invalid = || unavailable("invalid_request", "Invalid image annotation");
    let fields = stroke.as_object().ok_or_else(invalid)?;
    if fields.len() != 4
        || !["tool", "color", "width", "points"]
            .iter()
            .all(|key| fields.contains_key(*key))
    {
        return Err(invalid());
    }
    let tool = match stroke["tool"].as_str() {
        Some("pen") => Tool::Pen,
        Some("rectangle") => Tool::Rectangle,
        _ => return Err(invalid()),
    };
    let raw = stroke["color"].as_str().ok_or_else(invalid)?.as_bytes();
    if raw.len() != 7 || raw[0] != b'#' || !raw[1..].iter().all(u8::is_ascii_hexdigit) {
        return Err(invalid());
    }
    let hex = |index| {
        u8::from_str_radix(std::str::from_utf8(&raw[index..index + 2]).unwrap(), 16).unwrap()
    };
    let color = Rgba([hex(1), hex(3), hex(5), 255]);
    let width = number(&stroke["width"])
        .filter(|width| (0.001..=0.05).contains(width))
        .ok_or_else(invalid)?;
    Ok((tool, color, width))
}
pub(super) fn recipe(value: &Value) -> Result<Vec<Stroke>, Unavailable> {
    let invalid = || unavailable("invalid_request", "Invalid image annotation");
    let strokes = value
        .as_array()
        .filter(|strokes| !strokes.is_empty() && strokes.len() <= MAX_STROKES)
        .ok_or_else(|| {
            unavailable(
                "invalid_request",
                "Add at least one annotation before saving",
            )
        })?;
    let mut total = 0;
    let mut parsed = Vec::new();
    for stroke in strokes {
        let (tool, color, width) = parse_style(stroke)?;
        let points = stroke["points"]
            .as_array()
            .filter(|points| {
                points.len() >= 2
                    && points.len() <= MAX_POINTS
                    && (!matches!(tool, Tool::Rectangle) || points.len() == 2)
            })
            .ok_or_else(invalid)?;
        total += points.len();
        if total > MAX_POINTS {
            return Err(unavailable(
                "policy_limit",
                "This annotation has too many points",
            ));
        }
        let points = points
            .iter()
            .map(parse_point)
            .collect::<Result<Vec<_>, _>>()?;
        parsed.push(Stroke {
            tool,
            color,
            width,
            points,
        });
    }
    Ok(parsed)
}
fn parse_point(point: &Value) -> Result<(f64, f64), Unavailable> {
    let pair = point
        .as_array()
        .filter(|pair| pair.len() == 2)
        .ok_or_else(|| {
            unavailable(
                "invalid_request",
                "Annotation points must lie inside the image",
            )
        })?;
    let x = number(&pair[0]).filter(|value| (0.0..=1.0).contains(value));
    let y = number(&pair[1]).filter(|value| (0.0..=1.0).contains(value));
    x.zip(y).ok_or_else(|| {
        unavailable(
            "invalid_request",
            "Annotation points must lie inside the image",
        )
    })
}
