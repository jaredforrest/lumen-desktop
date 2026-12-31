use super::*;
pub(super) fn origin(rect: &Value, offset: (f64, f64)) -> Value {
    json!({"x":rect["x"].as_f64().unwrap_or(0.0)+offset.0,"y":rect["y"].as_f64().unwrap_or(0.0)+offset.1,
            "width":rect["width"],"height":rect["height"]})
}
impl Fixture {
    pub(super) fn paint(
        &self,
        mode: &str,
        phase: &str,
        under: &Raster,
        base_origin: (f64, f64),
        output: &Value,
    ) -> Result<Option<Value>> {
        let observed = self.state()?;
        let image = self.capture(&format!("{mode}-{phase}.png"))?;
        let regions = if phase == "base" {
            observed["regions"]
                .as_array()
                .ok_or("Regions missing")?
                .clone()
        } else {
            vec![observed["overlay"].clone()]
        };
        let mut records = Vec::new();
        let mut overlay_offset = (0.0, 0.0);
        for region in &regions {
            let capture = Capture {
                mode,
                phase,
                under,
                image: &image,
                output,
                observed: &observed,
            };
            let offset = if phase == "base" {
                base_origin
            } else {
                overlay_offset = capture.offset(region)?;
                overlay_offset
            };
            let box_ = origin(&region["rect"], offset);
            if !capture.measure(self, region, &box_, &mut records)? {
                return Ok(None);
            }
        }
        let capture = Capture {
            mode,
            phase,
            under,
            image: &image,
            output,
            observed: &observed,
        };
        let Some(unchanged) = capture.unchanged(self, base_origin, overlay_offset)? else {
            return Ok(None);
        };
        save(&self.opt.output.join("last-paint.json"), &json!(records))?;
        Ok(Some(
            json!({"state":observed,"regions":records,"unoccludedDocument":unchanged}),
        ))
    }
}
pub(super) struct Capture<'a> {
    pub mode: &'a str,
    pub phase: &'a str,
    pub under: &'a Raster,
    pub image: &'a Raster,
    pub output: &'a Value,
    pub observed: &'a Value,
}
impl Capture<'_> {
    fn offset(&self, region: &Value) -> Result<Point> {
        let output = self.output;
        let phase = self.phase;
        let window = &region["window"];
        let x = n(output, "x")? + n(output, "width")? - n(window, "width")? - n(window, "right")?;
        let y = n(output, "y")? + n(window, "top")?;
        let offset = if phase == "hud" {
            (
                n(output, "x")? + (n(output, "width")? - n(window, "width")?) / 2.0,
                n(output, "y")? + n(output, "height")?
                    - n(window, "height")?
                    - n(window, "bottom")?,
            )
        } else {
            (x, y)
        };
        Ok(offset)
    }
    fn measure(
        &self,
        fixture: &Fixture,
        region: &Value,
        box_: &Value,
        records: &mut Vec<Value>,
    ) -> Result<bool> {
        let Self {
            mode,
            phase,
            image,
            observed,
            ..
        } = *self;
        let crop = crop(image, box_)?;
        let role = region["role"].as_str().ok_or("Region role missing")?;
        crop.save(
            &fixture
                .opt
                .output
                .join(format!("{mode}-{phase}-{role}-crop.png")),
        )?;
        let points = self.samples(region, role, box_)?;
        let matches = points
            .iter()
            .filter(|p| p["error"].as_i64().unwrap_or(999) <= 3)
            .collect::<Vec<_>>();
        let foreground = color(&observed["foreground"])?;
        let ink = crop
            .p
            .chunks_exact(3)
            .filter(|p| (0..3).all(|i| (p[i] as i64 - foreground[i] as i64).abs() <= 3))
            .count();
        let measured = matches
            .iter()
            .filter_map(|p| {
                let a = p["actual"].as_array()?;
                let c = [
                    a[0].as_u64()? as u8,
                    a[1].as_u64()? as u8,
                    a[2].as_u64()? as u8,
                ];
                Some(contrast(foreground, c))
            })
            .fold(f64::INFINITY, f64::min);
        let measured = if measured.is_finite() { measured } else { 0.0 };
        records.push(json!({"role":role,"rect":box_,"matches":matches.len(),"samples":points,"textPixels":ink,
                    "minimumContrast":measured}));
        save(&fixture.opt.output.join("last-paint.json"), &json!(records))?;
        if matches.len() < 8 || ink < 8 {
            return Ok(false);
        }
        ensure(
            measured >= 4.5,
            format!("Contrast failed: {mode} {phase} {role}: {measured}"),
        )?;
        Ok(true)
    }
}
fn crop(image: &Raster, box_: &Value) -> Result<Raster> {
    let (x0, y0, x1, y1) = (
        round(n(&box_, "x")?),
        round(n(&box_, "y")?),
        round(n(&box_, "x")? + n(&box_, "width")?),
        round(n(&box_, "y")? + n(&box_, "height")?),
    );
    let crop = image.crop(x0, y0, x1, y1);
    Ok(crop)
}
