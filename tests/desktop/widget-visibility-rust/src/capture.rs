use super::*;
impl Driver {
    pub(super) fn geometry(&self, id: &str, output: &str, name: &str) -> Result<Value> {
        self.ipc_json("geometry", &[id, output, name])
    }
    pub(super) fn clock_painted(&self, image: &Image) -> Result<Vec<Value>> {
        let rect = self.geometry("clock-large", "HEADLESS-2", "widget-clock-content")?;
        let variation = image.variation([
            number(&rect, "x")? + 12.,
            number(&rect, "y")? + 8.,
            number(&rect, "x")? + number(&rect, "width")? - 12.,
            number(&rect, "y")? + 65.,
        ])?;
        Ok(if variation > 10. {
            Vec::new()
        } else {
            vec![json!({"output":"HEADLESS-2","clockTextVariation":variation,"minimum":10})]
        })
    }
    pub(super) fn capture_until(
        &self,
        name: &str,
        probe: impl Fn(&Image) -> Result<Vec<Value>>,
    ) -> Result<()> {
        let path = self.out.join(name);
        let mismatch_path = self
            .out
            .join(format!("{}-pixels.json", name.trim_end_matches(".png")));
        self.wait_for(&format!("painted {name}"), || {
            self.call("grim", &[path.to_str().ok_or("Non-UTF8 screenshot path")?])?;
            let image = Image::open(&path)?;
            let mismatches = probe(&image)?;
            save_json(&mismatch_path, &json!(mismatches))?;
            Ok(mismatches.is_empty())
        })
    }
    pub(super) fn colour_capture(&self, name: &str, coloured: bool) -> Result<()> {
        let rect = self.geometry("calendar-medium", "HEADLESS-1", "calendar-day-2026-11-01")?;
        self.capture_until(name, |image| {
            let pixel = image.pixel(
                number(&rect, "x")? + number(&rect, "width")? / 2. - 7.,
                number(&rect, "y")? + (number(&rect, "height")? - 4.) / 2.,
            )?;
            let matches = if coloured {
                pixel[0] > pixel[1].saturating_add(40) && pixel[0] > pixel[2].saturating_add(40)
            } else {
                pixel.iter().max().unwrap() - pixel.iter().min().unwrap() < 30
            };
            let mut mismatches = if matches {
                Vec::new()
            } else {
                vec![json!({"output":"HEADLESS-1","calendarPixel":pixel,"coloured":coloured})]
            };
            mismatches.extend(self.clock_painted(image)?);
            Ok(mismatches)
        })
    }
}
