use super::grid::{Capture, px};
use super::*;
pub(super) fn ink(pixels: &[[i32; 3]], kind: &str, item: &Value, bg: [i32; 3]) -> Result<usize> {
    let mut count = pixels
        .iter()
        .filter(|p| (0..3).any(|i| (p[i] - bg[i]).abs() > 15))
        .count();
    if kind == "symbol" {
        let ink = rgb(item["ink"].as_str().ok_or("ink")?)?;
        let d = [ink[0] - bg[0], ink[1] - bg[1], ink[2] - bg[2]];
        let norm = d.iter().map(|v| v * v).sum::<i32>() as f64;
        count = pixels
            .iter()
            .filter(|p| {
                let delta = [p[0] - bg[0], p[1] - bg[1], p[2] - bg[2]];
                let coverage = (0..3).map(|i| delta[i] * d[i]).sum::<i32>() as f64 / norm;
                coverage > 0.12
                    && coverage <= 1.1
                    && (0..3).all(|i| ((delta[i] as f64) - coverage * (d[i] as f64)).abs() < 20.0)
            })
            .count();
    }
    Ok(count)
}
pub(super) fn matches_sample(
    Capture { f, path, image }: Capture<'_>,
    desired: &str,
    item: &Value,
    bounds: [f64; 4],
    iw: f64,
) -> Result<bool> {
    if iw == 64.0
        && ["calendar", "notes", "reminders"]
            .iter()
            .any(|name| desired.ends_with(&format!("/{name}.svg")))
        && desired.contains("/reference-icons/")
    {
        if let Some((sample, expected)) = variant_sample(desired, bounds, image)? {
            if (0..3).any(|i| (sample[i] - expected[i]).abs() > 8) {
                write_json(
                    &f.opt.output.join("last-paint-mismatch.json"),
                    &json!({"reason":"source variant not presented",
                            "capture":path.file_name().unwrap().to_string_lossy(),"item":item,"observed":sample,
                            "expected":expected}),
                )?;
                return Ok(false);
            }
        }
    }
    Ok(true)
}
pub(super) fn validate(
    Capture { f, path, .. }: Capture<'_>,
    item: &Value,
    count: usize,
    kind: &str,
    [w, h]: [f64; 2],
) -> Result<bool> {
    if count < 4 {
        write_json(
            &f.opt.output.join("last-paint-mismatch.json"),
            &json!({"reason":"sample not painted with current role",
                    "capture":path.file_name().unwrap().to_string_lossy(),"item":item,"paintedPixels":count}),
        )?;
        return Ok(false);
    }
    if kind == "asset" {
        require(
            px(item, "rasterWidth")? >= w && px(item, "rasterHeight")? >= h,
            format!("undersized raster: {item}"),
        )?;
    }
    Ok(true)
}
