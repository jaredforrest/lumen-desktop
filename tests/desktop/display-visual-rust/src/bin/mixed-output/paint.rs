use super::*;
fn crop_from(
    raster: &Raster,
    box_: &Value,
    display_rect: &Value,
    scale: f64,
    local: [f64; 4],
) -> Result<Raster> {
    let x = number(box_, "x")? - number(display_rect, "x")? + local[0];
    let y = number(box_, "y")? - number(display_rect, "y")? + local[1];
    Ok(raster.crop(
        round(x * scale),
        round(y * scale),
        round((x + local[2]) * scale),
        round((y + local[3]) * scale),
    ))
}
pub(super) fn paint(
    f: &Session,
    path: &Path,
    kind: &str,
    Output {
        output,
        scale,
        display,
    }: Output<'_>,
    (box_, before): (&Value, &Value),
) -> Result<Option<Value>> {
    f.capture(path, &["-o", output, "-s", &scale.to_string()])?;
    let image = Raster::read(path)?;
    let rect = &display["rect"];

    dimensions(&image, display, scale)?;
    let body = if kind == "native" {
        crop_from(&image, box_, rect, scale, [300.0, 250.0, 20.0, 20.0])?
    } else {
        crop_from(&image, box_, rect, scale, [500.0, 20.0, 20.0, 20.0])?
    };
    let painted = body
        .each()
        .filter(|p| {
            p.iter().max().unwrap() - p.iter().min().unwrap() < 12 && *p.iter().min().unwrap() > 200
        })
        .count();
    if body.width * body.height == 0
        || (painted as f64) < ((body.width * body.height) as f64) * 0.95
    {
        return Ok(None);
    }
    let mut regions = serde_json::Map::new();
    if kind == "native" {
        let Some(controls) = controls(&image, box_, rect, scale)? else {
            return Ok(None);
        };
        regions.insert("nativeControls".into(), controls);
        let Some(details) = details(&image, box_, rect, scale, before)? else {
            return Ok(None);
        };
        regions.extend(details);
    }
    let samples = samples(&image, box_, rect, scale)?;
    Ok(Some(
        json!({"physical":[image.width,image.height],"paint":regions,"edgeSamples":samples}),
    ))
}

fn dimensions(image: &Raster, display: &Value, scale: f64) -> Result<()> {
    let rect = &display["rect"];
    ensure(
        (image.width as f64 - number(rect, "width")? * scale).abs() <= 1.0
            && (image.height as f64 - number(rect, "height")? * scale).abs() <= 1.0,
        format!(
            "Capture physical size does not match output: {}x{} {rect} scale {scale}",
            image.width, image.height
        ),
    )?;
    let mode = &display["current_mode"];
    ensure(
        (image.width as f64 - number(mode, "width")?).abs() <= 1.0
            && (image.height as f64 - number(mode, "height")?).abs() <= 1.0,
        "Capture physical size does not match output mode",
    )?;
    Ok(())
}
fn controls(image: &Raster, box_: &Value, rect: &Value, scale: f64) -> Result<Option<Value>> {
    let mut controls = Vec::new();
    for (offset, expected) in [
        (20, [255, 95, 87]),
        (40, [254, 188, 46]),
        (60, [40, 200, 64]),
    ] {
        let x = round((number(box_, "x")? - number(rect, "x")? + offset as f64) * scale);
        let y = round((number(box_, "y")? - number(rect, "y")? - 16.0) * scale);
        let color = image.pixel(x, y);
        if (0..3).any(|c| (color[c] as i64 - expected[c]).abs() > 1) {
            return Ok(None);
        }
        controls.push(json!({"pixel":[x,y],"rgb":color}));
    }
    Ok(Some(Value::Array(controls)))
}
fn details(
    image: &Raster,
    box_: &Value,
    rect: &Value,
    scale: f64,
    before: &Value,
) -> Result<Option<serde_json::Map<String, Value>>> {
    let mut regions = serde_json::Map::new();
    for name in ["label", "icon"] {
        let target = &before[name];
        let crop = crop_from(
            &image,
            box_,
            rect,
            scale,
            [
                number(target, "x")?,
                number(target, "y")?,
                number(target, "width")?,
                number(target, "height")?,
            ],
        )?;
        let count = crop
            .each()
            .filter(|p| *p.iter().min().unwrap() < 180)
            .count();
        if (count as f64) < 10.0 * scale * scale {
            return Ok(None);
        }
        regions.insert(
            name.into(),
            json!({"physical":[crop.width,crop.height],"paintedPixels":count}),
        );
    }
    Ok(Some(regions))
}
fn samples(image: &Raster, box_: &Value, rect: &Value, scale: f64) -> Result<Value> {
    let mut samples = serde_json::Map::new();
    for (name, x, y) in [
        ("topLeft", 0.0, 0.0),
        ("innerCorner", 10.0, 10.0),
        ("leftInterior", 4.0, 180.0),
        ("rightInterior", number(box_, "width")? - 5.0, 180.0),
    ] {
        let px = round((number(box_, "x")? - number(rect, "x")? + x) * scale);
        let py = round((number(box_, "y")? - number(rect, "y")? + y) * scale);
        ensure(
            px >= 0 && py >= 0 && px < image.width && py < image.height,
            "Edge sample outside capture",
        )?;
        samples.insert(
            name.into(),
            json!({"pixel":[px,py],"rgb":image.pixel(px,py)}),
        );
    }
    Ok(Value::Object(samples))
}
