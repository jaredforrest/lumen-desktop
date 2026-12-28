use super::*;
impl Capture<'_> {
    pub(super) fn samples(&self, region: &Value, role: &str, box_: &Value) -> Result<Vec<Value>> {
        let image = self.image;
        let mut points = Vec::new();
        let base_color = color(&region["color"])?;
        let alpha = n(&region["color"], "a")?;
        for fy in [0.2, 0.4, 0.6, 0.8] {
            for fx in [0.15, 0.3, 0.5, 0.7, 0.85] {
                let x = round(n(&box_, "x")? + n(&box_, "width")? * fx);
                let y = round(n(&box_, "y")? + n(&box_, "height")? * fy);
                let underlying = self.underlying(x, y, role)?;
                let expected = [0, 1, 2].map(|i| {
                    round(base_color[i] as f64 * alpha + underlying[i] as f64 * (1.0 - alpha)) as u8
                });
                let actual = image.pixel(x, y);
                let error = (0..3)
                    .map(|i| (actual[i] as i64 - expected[i] as i64).abs())
                    .max()
                    .unwrap_or(0);
                points.push(json!({"x":x,"y":y,"actual":actual,"expected":expected,"error":error}));
            }
        }
        Ok(points)
    }
    fn underlying(&self, x: i64, y: i64, role: &str) -> Result<[u8; 3]> {
        let Self {
            phase,
            under,
            output,
            ..
        } = *self;
        let underlying = if phase == "base" && role == "sidebar" {
            under.pixel(
                round(n(output, "x")?) + (x - round(n(output, "x")?)).rem_euclid(64),
                round(n(output, "y")?) + (y - round(n(output, "y")?)).rem_euclid(64),
            )
        } else {
            under.pixel(x, y)
        };
        Ok(underlying)
    }
    pub(super) fn unchanged(
        &self,
        fixture: &Fixture,
        base_origin: Point,
        overlay_offset: Point,
    ) -> Result<Option<Vec<Value>>> {
        let Self {
            phase, observed, ..
        } = *self;
        let mut unchanged = Vec::new();
        if phase != "base" {
            let document = observed["regions"]
                .as_array()
                .and_then(|r| r.iter().find(|r| r["role"] == "document"))
                .ok_or("Document region missing")?;
            let box_ = origin(&document["rect"], base_origin);
            let w = &observed["overlay"]["window"];
            let host = (
                overlay_offset.0,
                overlay_offset.1,
                overlay_offset.0 + n(w, "width")?,
                overlay_offset.1 + n(w, "height")?,
            );
            unchanged = self.compare(&box_, host)?;
            if unchanged.len() < 6
                || unchanged
                    .iter()
                    .any(|r| r["error"].as_i64().unwrap_or(999) > 3)
            {
                save(
                    &fixture.opt.output.join("last-occlusion.json"),
                    &json!(unchanged),
                )?;
                return Ok(None);
            }
        }
        Ok(Some(unchanged))
    }
    fn compare(&self, box_: &Value, host: (f64, f64, f64, f64)) -> Result<Vec<Value>> {
        let Self {
            image,
            under,
            observed,
            ..
        } = *self;
        let mut unchanged = Vec::new();
        for fy in [0.25, 0.5, 0.75] {
            for fx in [0.1, 0.3, 0.5, 0.7, 0.9] {
                let x = round(n(&box_, "x")? + n(&box_, "width")? * fx);
                let y = round(n(&box_, "y")? + n(&box_, "height")? * fy);
                if host.0 - 16.0 <= x as f64
                    && x as f64 <= host.2 + 16.0
                    && host.1 - 16.0 <= y as f64
                    && y as f64 <= host.3 + 16.0
                {
                    continue;
                }
                let before = under.pixel(x, y);
                let content = color(&observed["content"])?;
                if (0..3)
                    .map(|i| (before[i] as i64 - content[i] as i64).abs())
                    .max()
                    .unwrap_or(0)
                    > 3
                {
                    continue;
                }
                let after = image.pixel(x, y);
                let error = (0..3)
                    .map(|i| (before[i] as i64 - after[i] as i64).abs())
                    .max()
                    .unwrap_or(0);
                unchanged.push(json!({"x":x,"y":y,"before":before,"after":after,"error":error}));
            }
        }
        Ok(unchanged)
    }
}
