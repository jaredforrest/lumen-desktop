use super::*;
impl Driver {
    pub(super) fn compare_corners(&self, node: &Value) -> Result<()> {
        if let Some(reference) = &self.opt.corner_reference {
            require(
                env::var("LUMEN_RELEASE_SCALE").unwrap_or("1".into()) == "1",
                "Corner reference comparison currently requires 100 percent scale",
            )?;
            let other = read_json(&reference.join("window-visual-specimen.json"))?;
            let actual = RgbImage::open(&self.run.join("window-corners.png"))?;
            let expected = RgbImage::open(&reference.join("window-corners.png"))?;
            let mut errors = Vec::new();
            for right in [false, true] {
                errors.push(Self::compare(node, &other, &actual, &expected, right)?);
            }
            save_json(
                &self.run.join("corner-comparison.json"),
                &json!({"meanChannelErrors":errors,"threshold":2.0,"reference":reference,"regionSize":12}),
            )?;
            require(
                errors.iter().all(|error| *error <= 2.0),
                format!("Corner pixels diverged from matched renderer reference: {errors:?}"),
            )?;
        }
        Ok(())
    }
    fn compare(
        node: &Value,
        other: &Value,
        actual: &RgbImage,
        expected: &RgbImage,
        right: bool,
    ) -> Result<f64> {
        let (ax, ay) = origin(node, right)?;
        let (bx, by) = origin(other, right)?;
        require(
            ax + 12 <= actual.width
                && ay + 12 <= actual.height
                && bx + 12 <= expected.width
                && by + 12 <= expected.height,
            "Corner comparison outside image",
        )?;
        let mut sum = 0u64;
        for y in 0..12 {
            for x in 0..12 {
                for channel in 0..3 {
                    sum += actual.pixel(ax + x, ay + y)[channel]
                        .abs_diff(expected.pixel(bx + x, by + y)[channel])
                        as u64;
                }
            }
        }
        Ok(sum as f64 / (12. * 12. * 3.))
    }
}
fn origin(n: &Value, right: bool) -> Result<(usize, usize)> {
    let x = integer(&n["rect"], "x")?
        + if right {
            integer(&n["rect"], "width")? - 12
        } else {
            0
        };
    let y = integer(&n["rect"], "y")? - integer(&n["deco_rect"], "height")?;
    require(x >= 0 && y >= 0, "Corner outside capture")?;
    Ok((x as usize, y as usize))
}
