use super::*;
pub(super) fn ink(histogram: &str, rgb: [u8; 3]) -> Result<usize> {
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
            .map(|v| v.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if channels.len() == 3
            && channels
                .iter()
                .enumerate()
                .all(|(i, v)| (v - rgb[i] as i32).abs() <= 32)
        {
            pixels += count.trim().parse::<usize>()?
        }
    }
    Ok(pixels)
}
fn measure(ctx: &Context, capture: &Path, body: &Value, text: &Value) -> Result<Option<Value>> {
    let rect = &text["rect"];
    let x = (body["x"].as_f64().unwrap_or(0.) + rect["x"].as_f64().unwrap_or(0.)).round() as i64;
    let y = (body["y"].as_f64().unwrap_or(0.) + rect["y"].as_f64().unwrap_or(0.)).round() as i64;
    let w = rect["width"].as_f64().unwrap_or(0.).round() as i64;
    let h = rect["height"].as_f64().unwrap_or(0.).round() as i64;
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    let color = text["color"].as_str().ok_or("Text color")?;
    if !color.starts_with('#') || color.len() < 7 {
        return Ok(None);
    }
    let rgb = [
        u8::from_str_radix(&color[1..3], 16)?,
        u8::from_str_radix(&color[3..5], 16)?,
        u8::from_str_radix(&color[5..7], 16)?,
    ];
    let histogram = ctx.call(
        "magick",
        &[
            &path(&capture),
            "-crop",
            &format!("{w}x{h}+{x}+{y}"),
            "+repage",
            "-format",
            "%c",
            "histogram:info:",
        ],
    )?;
    let pixels = ink(&histogram, rgb)?;
    Ok(Some(
        json!({"text":text["text"],"inkPixels":pixels,"cropPixels":w*h,"rect":rect}),
    ))
}
fn wanted(row: &Value) -> &str {
    let wanted = if row["family"] == "switcher" {
        row["switcherLabel"].as_str().unwrap_or("")
    } else if row["wanted"] == "Open" || row["wanted"] == "Show Folder" {
        row["wanted"].as_str().unwrap_or("")
    } else {
        row["currentLabel"].as_str().unwrap_or("")
    };
    wanted
}
pub(super) fn painted(ctx: &Context, name: &str, selected_only: bool) -> Result<Value> {
    let row = state(ctx)?;
    let capture = ctx.opt.output.join(format!("{name}.png"));
    ctx.picture(&format!("{name}.png"))?;
    let wanted = wanted(&row);
    let receipts = measure_labels(ctx, &capture, &row, wanted, selected_only)?;
    let required: Vec<_> = receipts.iter().filter(|r| r["text"] == wanted).collect();
    need(
        !required.is_empty()
            && required.iter().all(|r| {
                r["inkPixels"].as_u64().unwrap_or(0) >= 4
                    && (r["inkPixels"].as_f64().unwrap_or(f64::INFINITY))
                        < (r["cropPixels"].as_f64().unwrap_or(0.) * 0.6)
            }),
        format!("Launcher label not painted: {name} {wanted} {receipts:?}"),
    )?;
    save(
        &ctx.opt.output.join(format!("{name}-paint.json")),
        &json!({"state":row,"receipts":receipts}),
    )?;
    Ok(json!({"capture":capture,"ink":required}))
}

fn measure_labels(
    ctx: &Context,
    capture: &Path,
    row: &Value,
    wanted: &str,
    selected_only: bool,
) -> Result<Vec<Value>> {
    let body = &row["body"];

    let texts = row["texts"].as_array().ok_or("Missing launcher texts")?;
    let mut receipts = Vec::new();
    for text in texts {
        if text["text"].as_str() != Some(wanted) && (row["family"] != "switcher" || selected_only) {
            continue;
        }
        if row["family"] == "switcher" && selected_only && text["text"] != row["switcherLabel"] {
            continue;
        }
        if let Some(receipt) = measure(ctx, capture, body, text)? {
            receipts.push(receipt);
        }
    }
    Ok(receipts)
}
