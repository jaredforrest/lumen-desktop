use super::*;

pub(super) fn validate_metrics(requested: &[Value], rendered: &Value) -> Result<()> {
    let shaped = rendered["cases"]
        .as_array()
        .ok_or("Probe cases are missing")?;
    if shaped.len() != requested.len() {
        return Err("Probe returned the wrong number of cases".into());
    }
    for (case, result) in requested.iter().zip(shaped) {
        let name = case["name"].as_str().ok_or("Case name is missing")?;
        if result["name"] != case["name"] || result["text"] != case["text"] {
            return Err(format!("Text specimen changed: {name}").into());
        }
        if result["width"].as_f64().unwrap_or(0.0) <= 0.0 {
            return Err(format!("Text width is empty: {name}").into());
        }
        if result["height"].as_f64().unwrap_or(0.0) <= 0.0 {
            return Err(format!("Text height is empty: {name}").into());
        }
        if case["tabular"] == true {
            let widths = result["digitWidths"]
                .as_array()
                .ok_or("Digit widths are missing")?;
            let digits: Vec<f64> = widths
                .iter()
                .map(|width| width.as_f64().unwrap_or(f64::NAN))
                .collect();
            if digits.len() != 10 || digits.iter().any(|width| !width.is_finite()) {
                return Err("Tabular digit measurements are incomplete".into());
            }
            let min = digits.iter().copied().fold(f64::INFINITY, f64::min);
            let max = digits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if max - min >= 0.02 {
                return Err(format!("Tabular digit widths diverged: {name}").into());
            }
        }
    }
    Ok(())
}
pub(super) fn painted_row(image: &RgbImage, index: usize, scale: u32) -> Result<bool> {
    let x0 = 24 * scale;
    let x1 = 1376 * scale;
    let y0 = (37 + index as u32 * 76) * scale;
    let y1 = (75 + index as u32 * 76) * scale;
    if x1 > image.width() || y1 > image.height() {
        return Err("Probe image is smaller than the declared corpus".into());
    }
    let mut sum = [0.0_f64; 3];
    let mut squares = [0.0_f64; 3];
    let count = f64::from((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        for x in x0..x1 {
            let pixel = image.get_pixel(x, y).0;
            for channel in 0..3 {
                let value = f64::from(pixel[channel]);
                sum[channel] += value;
                squares[channel] += value * value;
            }
        }
    }
    Ok((0..3).any(|channel| {
        let mean = sum[channel] / count;
        ((squares[channel] / count) - mean * mean).max(0.0).sqrt() > 2.0
    }))
}
pub(super) fn color_emoji_in_row(image: &RgbImage, index: usize, scale: u32) -> bool {
    let x0 = 24 * scale;
    let x1 = 1376 * scale;
    let y0 = (37 + index as u32 * 76) * scale;
    let y1 = (75 + index as u32 * 76) * scale;
    (y0..y1).any(|y| {
        (x0..x1).any(|x| {
            let pixel = image.get_pixel(x, y).0;
            let low = *pixel.iter().min().unwrap();
            let high = *pixel.iter().max().unwrap();
            high - low > 45
        })
    })
}
