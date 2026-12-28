use super::*;
fn caption_ink(caption: &Value) -> Result<[u8; 3]> {
    let color = caption["color"].as_str().ok_or("Missing caption ink")?;
    need(
        color.len() == 7 && color.starts_with('#'),
        "Invalid caption ink",
    )?;
    let ink = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    Ok(ink)
}
fn painted_caption(ctx: &Context, capture: &Path, caption: &Value) -> Result<bool> {
    let ink = caption_ink(caption)?;
    let rect = &caption["rect"];
    let x = rect["x"].as_f64().ok_or("Missing caption x")?.floor() as i64;
    let y = rect["y"].as_f64().ok_or("Missing caption y")?.floor() as i64;
    let width = (rect["width"].as_f64().ok_or("Missing caption width")? + 1.0) as i64;
    let height = (rect["height"].as_f64().ok_or("Missing caption height")? + 1.0) as i64;
    let histogram = ctx.call(
        "magick",
        &[
            &path(capture),
            "-crop",
            &format!("{width}x{height}+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let mut pixels = 0usize;
    for line in histogram.lines() {
        let Some((count, rest)) = line.trim().split_once(':') else {
            continue;
        };
        let Some((_, tuple)) = rest.split_once('(') else {
            continue;
        };
        let Some((tuple, _)) = tuple.split_once(')') else {
            continue;
        };
        let channels = tuple
            .split(',')
            .take(3)
            .map(|part| part.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if channels.len() == 3
            && channels
                .iter()
                .enumerate()
                .all(|(index, value)| (value - ink[index] as i32).abs() < 30)
        {
            pixels += count.trim().parse::<usize>()?;
        }
    }
    Ok(pixels >= 10)
}

fn resize(ctx: &Context, dimension: &str) -> Result<()> {
    ctx.checked(&format!("output HEADLESS-1 resolution {dimension}"))?;
    save(
        &ctx.opt.output.join(format!("state-after-{dimension}.json")),
        &state(ctx)?,
    )?;
    let width: i64 = dimension
        .split('x')
        .next()
        .ok_or("Missing resolution")?
        .parse()?;
    wait("desktop resize", || {
        Ok((state(ctx)?["width"] == width).then_some(()))
    })?;
    Ok(())
}
fn configure(ctx: &Context, mode: &str, scale: f64) -> Result<Value> {
    ctx.ipc("configure", &[mode, &scale.to_string()])?;
    let expected = (11.0 * scale + 0.5) as i64;
    wait("desktop caption scaling", || {
        let row = state(ctx)?;
        Ok((row["items"].as_array().is_some_and(|items| {
            items
                .iter()
                .filter(|item| item["overflow"] == false)
                .all(|item| item["caption"]["size"] == expected)
        }))
        .then_some(()))
    })?;
    let row = state(ctx)?;
    need(
        row["items"].as_array().is_some_and(|items| {
            items
                .iter()
                .filter(|item| item["overflow"] == false)
                .all(|item| item["icon"]["width"] == 46 && item["icon"]["height"] == 46)
        }),
        "Desktop icon optical size changed",
    )?;
    Ok(row)
}
fn measure(
    row: &Value,
    dimension: &str,
    mode: &str,
    scale: f64,
    baseline_widths: &mut BTreeMap<String, f64>,
) -> Result<()> {
    for item in row["items"]
        .as_array()
        .ok_or("Missing desktop items")?
        .iter()
        .filter(|item| item["overflow"] == false)
    {
        let key = item["key"]
            .as_str()
            .ok_or("Missing desktop key")?
            .to_owned();
        let caption = &item["caption"];
        let ratio = caption["naturalWidth"]
            .as_f64()
            .ok_or("Missing natural caption width")?
            / caption["rect"]["width"]
                .as_f64()
                .ok_or("Missing caption width")?;
        if scale == 1.0 {
            baseline_widths.insert(key, ratio);
        } else {
            need(
                ratio
                    <= baseline_widths
                        .get(&key)
                        .copied()
                        .ok_or("Missing baseline caption")?
                        + 0.015,
                format!("Caption capacity narrowed: {dimension} {mode} {scale} {key}"),
            )?;
        }
    }
    Ok(())
}
fn capture(ctx: &Context, row: &Value, dimension: &str, mode: &str, scale: f64) -> Result<Value> {
    let capture = format!("desktop-{dimension}-{mode}-{scale}.png");
    ctx.picture(&capture)?;
    for item in row["items"]
        .as_array()
        .ok_or("Missing desktop items")?
        .iter()
        .filter(|item| item["overflow"] == false)
    {
        need(
            painted_caption(ctx, &ctx.opt.output.join(&capture), &item["caption"])?,
            format!(
                "Desktop caption not painted: {dimension} {mode} {scale}: {}",
                item["path"]
            ),
        )?;
    }
    Ok(json!({"mode":mode,"scale":scale,"dimension":dimension,"state":row,"capture":capture}))
}
pub(super) fn check(ctx: &Context, checks: &mut Vec<Value>) -> Result<()> {
    for dimension in ["1200x900", "700x600"] {
        resize(ctx, dimension)?;
        for mode in ["light", "dark"] {
            let mut baseline_widths = BTreeMap::<String, f64>::new();
            for scale in [1.0, 1.15, 1.3, 1.5] {
                let row = configure(ctx, mode, scale)?;
                measure(&row, dimension, mode, scale, &mut baseline_widths)?;
                checks.push(capture(ctx, &row, dimension, mode, scale)?);
            }
        }
    }
    Ok(())
}
