use super::{AtomicBool, Rgba, RgbaImage, Stroke, Tool, Unavailable, canceled, unavailable};
const MAX_RENDER_WORK: f64 = 64_000_000.0;
pub(super) fn plan(
    strokes: &[Stroke],
    size: (u32, u32),
) -> Result<Vec<(Tool, Rgba<u8>, Vec<(i32, i32)>, i32)>, Unavailable> {
    let mut work = 0.0;
    let mut result = Vec::new();
    for stroke in strokes {
        let points = stroke
            .points
            .iter()
            .map(|(x, y)| {
                (
                    (x * (size.0 - 1) as f64).round() as i32,
                    (y * (size.1 - 1) as f64).round() as i32,
                )
            })
            .collect::<Vec<_>>();
        let width = (stroke.width * size.0.min(size.1) as f64).round().max(1.0) as i32;
        let cost = match stroke.tool {
            Tool::Rectangle => {
                let (a, b) = (points[0], points[1]);
                (2 * ((b.0 - a.0).abs() + (b.1 - a.1).abs()) * width + 4 * width * width) as f64
            }
            Tool::Pen => {
                points
                    .windows(2)
                    .map(|pair| {
                        let (a, b) = (pair[0], pair[1]);
                        (((b.0 - a.0) as f64).hypot((b.1 - a.1) as f64) + width as f64)
                            * width as f64
                    })
                    .sum::<f64>()
                    + (width * width) as f64
            }
        };
        work += cost;
        if work > MAX_RENDER_WORK {
            return Err(unavailable(
                "policy_limit",
                "This drawing is too complex at this image size; undo or use fewer strokes",
            ));
        }
        result.push((stroke.tool, stroke.color, points, width));
    }
    Ok(result)
}
fn segment(image: &mut RgbaImage, a: (i32, i32), b: (i32, i32), width: i32, color: Rgba<u8>) {
    let dx = (b.0 - a.0) as f64;
    let dy = (b.1 - a.1) as f64;
    let length_squared = dx * dx + dy * dy;
    let radius = (width as f64 / 2.0).max(0.5);
    let horizontal = dx.abs() >= dy.abs();
    let major = if horizontal {
        (a.0.min(b.0), a.0.max(b.0), image.width())
    } else {
        (a.1.min(b.1), a.1.max(b.1), image.height())
    };
    let extent = (radius + 1.0).ceil() as i32;
    let first = (major.0 - extent).max(0);
    let last = (major.1 + extent).min(major.2 as i32 - 1);
    let slope = if horizontal {
        if dx == 0.0 { 0.0 } else { dy / dx }
    } else {
        if dy == 0.0 { 0.0 } else { dx / dy }
    };
    let band = (radius * (1.0 + slope * slope).sqrt() + 2.0).ceil() as i32;
    for major_at in first..=last {
        let center = if horizontal {
            a.1 as f64 + slope * (major_at - a.0) as f64
        } else {
            a.0 as f64 + slope * (major_at - a.1) as f64
        };
        let max_minor = if horizontal {
            image.height()
        } else {
            image.width()
        };
        for minor_at in
            ((center as i32 - band).max(0))..=((center as i32 + band).min(max_minor as i32 - 1))
        {
            let (x, y) = if horizontal {
                (major_at, minor_at)
            } else {
                (minor_at, major_at)
            };
            let projection = if length_squared == 0.0 {
                0.0
            } else {
                (((x - a.0) as f64 * dx + (y - a.1) as f64 * dy) / length_squared).clamp(0.0, 1.0)
            };
            let nearest_x = a.0 as f64 + projection * dx;
            let nearest_y = a.1 as f64 + projection * dy;
            if ((x as f64 - nearest_x).powi(2) + (y as f64 - nearest_y).powi(2)).sqrt() <= radius {
                image.put_pixel(x as u32, y as u32, color);
            }
        }
    }
}
pub(super) fn draw(
    image: &mut RgbaImage,
    plan: &[(Tool, Rgba<u8>, Vec<(i32, i32)>, i32)],
    cancel: &AtomicBool,
) -> Result<(), Unavailable> {
    for (tool, color, points, width) in plan {
        canceled(cancel)?;
        match tool {
            Tool::Pen => {
                for pair in points.windows(2) {
                    segment(image, pair[0], pair[1], *width, *color);
                }
            }
            Tool::Rectangle => {
                let (a, b) = (points[0], points[1]);
                let (left, right) = (a.0.min(b.0), a.0.max(b.0));
                let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
                for (start, end) in [
                    ((left, top), (right, top)),
                    ((right, top), (right, bottom)),
                    ((right, bottom), (left, bottom)),
                    ((left, bottom), (left, top)),
                ] {
                    segment(image, start, end, *width, *color);
                }
            }
        }
    }
    Ok(())
}
