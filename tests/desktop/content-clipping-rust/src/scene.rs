use super::*;
pub(super) struct Scene<'a> {
    current: &'a Value,
    screen: &'a Value,
    status: &'a Value,
    pub origin_x: f64,
    pub origin_y: f64,
    surface_width: f64,
    surface_height: f64,
    scale: f64,
    frame_radius: f64,
}
impl<'a> Scene<'a> {
    pub(super) fn new(
        current: &'a Value,
        display: &'a Value,
        status: &'a Value,
        scale: f64,
        frame_radius: f64,
    ) -> Result<Self> {
        let box_rect = &current["rect"];
        let screen = &display["rect"];
        let client = &current["window_rect"];
        let surface = &status["surface"];
        let origin_x = number(&box_rect["x"])? + number(&client["x"])? + number(&surface["x"])?
            - number(&screen["x"])?;
        let origin_y = number(&box_rect["y"])? + number(&client["y"])? + number(&surface["y"])?
            - number(&screen["y"])?;
        let surface_width = number(&surface["width"])?;
        let surface_height = number(&surface["height"])?;
        Ok(Self {
            current,
            screen,
            status,
            origin_x,
            origin_y,
            surface_width,
            surface_height,
            scale,
            frame_radius,
        })
    }
    pub(super) fn paint(&self, fixture: &Fixture, image: &Path) -> Result<Vec<Value>> {
        let Self {
            scale,
            status,
            surface_width,
            surface_height,
            origin_x,
            origin_y,
            ..
        } = *self;
        let image_text = image.to_str().ok_or("Image path")?;
        let painted_samples = wait("painted edges", || {
            fixture.call(
                "grim",
                &["-o", "HEADLESS-1", "-s", &scale.to_string(), image_text],
            )?;
            let capture = Capture::read(&image)?;
            let mut samples = Vec::new();
            for (x, y) in [
                (4.0, surface_height / 2.0),
                (surface_width - 4.0, surface_height / 2.0),
                (surface_width / 2.0, 4.0),
                (surface_width / 2.0, surface_height - 4.0),
            ] {
                let col = ((x + number(&status["scroll"]["x"])?) / 128.0).floor() as i64;
                let row = ((y + number(&status["scroll"]["y"])?) / 128.0).floor() as i64;
                let expected = match (col + row).rem_euclid(3) {
                    0 => [255, 0, 255],
                    1 => [0, 255, 0],
                    _ => [0, 255, 255],
                };
                let px = ((origin_x + x) * scale).round_ties_even() as i64;
                let py = ((origin_y + y) * scale).round_ties_even() as i64;
                let actual = capture.pixel(px, py)?;
                if !pixel_match(actual, expected) {
                    return Ok(None);
                }
                samples.push(json!({"pixel":[px,py],"rgb":actual}));
            }
            Ok(Some(samples))
        })?;
        Ok(painted_samples)
    }
    pub(super) fn inspect(
        &self,
        capture: &Capture,
        effects: bool,
    ) -> Result<(usize, Vec<Value>, i64, i64)> {
        let Self {
            status,
            scale,
            origin_x,
            origin_y,
            surface_width,
            surface_height,
            frame_radius,
            ..
        } = *self;
        let radius = radius(status)?;
        let left = raster_origin(origin_x, scale)?;
        let right = raster_origin(origin_x + surface_width, scale)?;
        let top = raster_origin(origin_y, scale)?;
        let bottom_pixel = raster_origin(origin_y + surface_height, scale)?;
        let band = (radius.max(frame_radius) * scale).ceil() as i64 + 4;
        let coordinates = super::capture::coordinates(left, right, top, bottom_pixel, band);
        let mut painted = 0usize;
        let mut violations = Vec::<Value>::new();
        for (px, py) in coordinates {
            if px < 0 || py < 0 || px >= capture.width as i64 || py >= capture.height as i64 {
                continue;
            }
            if !vivid(capture.pixel(px, py)?) {
                continue;
            }
            painted += 1;
            let x = (px as f64 + 0.5 - left as f64) / scale;
            let y = (py as f64 + 0.5 - top as f64) / scale;
            let outside = self.outside((x, y), (px, py), radius, effects)?;
            if outside && violations.len() < 30 {
                violations.push(json!([px, py]));
            }
        }
        Ok((painted, violations, left, top))
    }
    fn outside(
        &self,
        (x, y): (f64, f64),
        (px, py): (i64, i64),
        radius: f64,
        effects: bool,
    ) -> Result<bool> {
        let Self {
            surface_width,
            surface_height,
            scale,
            ..
        } = *self;
        let mut outside =
            outside_frame((x, y), (surface_width, surface_height), radius, 1.0 / scale)
                .map_err(|e| fail(format!("Frame oracle: {e:?}")))?;
        if effects {
            outside |= self.outside_compositor(px, py)?;
        }
        Ok(outside)
    }
    fn outside_compositor(&self, px: i64, py: i64) -> Result<bool> {
        let Self {
            current,
            screen,
            scale,
            frame_radius,
            ..
        } = *self;
        let box_rect = &current["rect"];
        let outer_x = number(&box_rect["x"])? - number(&screen["x"])?;
        let outer_y = number(&box_rect["y"])?
            - number(&current["deco_rect"]["height"])?
            - number(&screen["y"])?;
        let outer_width = number(&box_rect["width"])?;
        let outer_height = number(&box_rect["height"])? + number(&current["deco_rect"]["height"])?;
        let fx = (px as f64 + 0.5 - raster_origin(outer_x, scale)? as f64) / scale;
        let fy = (py as f64 + 0.5 - raster_origin(outer_y, scale)? as f64) / scale;
        outside_frame(
            (fx, fy),
            (outer_width, outer_height),
            frame_radius,
            1.0 / scale,
        )
        .map_err(|e| fail(format!("Compositor frame oracle: {e:?}")))
    }
}
fn radius(status: &Value) -> Result<f64> {
    let radius = if boolean(&status["maskActive"])? {
        number(&status["maskRadius"])?
    } else {
        0.0
    };
    Ok(radius)
}
