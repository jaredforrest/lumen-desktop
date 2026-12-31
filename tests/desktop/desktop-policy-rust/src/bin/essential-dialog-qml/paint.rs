use super::*;
fn ink(path: &Path, item: &Value) -> Result<usize> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes)?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err("Expected RGB capture".into()),
    };
    let (x, y, width, height, target) = text_region(item, &info)?;
    let mut count = 0;
    for row in y..y + height {
        for col in x..x + width {
            let start = (row * info.width as usize + col) * channels;
            if bytes[start..start + 3]
                .iter()
                .zip(target)
                .all(|(a, b)| a.abs_diff(b) < 32)
            {
                count += 1;
            }
        }
    }
    need(
        count >= 20 && count < width * height * 65 / 100,
        format!("Final action label has no bounded painted ink: {count}"),
    )?;
    Ok(count)
}

fn text_region(
    item: &Value,
    info: &png::OutputInfo,
) -> Result<(usize, usize, usize, usize, [u8; 3])> {
    let rect = &item["rect"];
    let x = rect["x"].as_f64().ok_or("x")?.round().max(0.) as usize;
    let y = rect["y"].as_f64().ok_or("y")?.round().max(0.) as usize;
    let width = rect["width"].as_f64().ok_or("width")?.round().max(0.) as usize;
    let height = rect["height"].as_f64().ok_or("height")?.round().max(0.) as usize;
    need(
        width > 0
            && height > 0
            && x + width <= info.width as usize
            && y + height <= info.height as usize,
        "Paint crop outside capture",
    )?;
    let colour = item["color"].as_str().ok_or("colour")?;
    let rgb = &colour[colour.len() - 6..];
    let target = [
        u8::from_str_radix(&rgb[0..2], 16)?,
        u8::from_str_radix(&rgb[2..4], 16)?,
        u8::from_str_radix(&rgb[4..6], 16)?,
    ];
    Ok((x, y, width, height, target))
}
pub(super) fn report(output: &Path, text: &str, runtime_ipc_bytes: usize) -> Result<()> {
    let line = text
        .lines()
        .find_map(|line| {
            line.split_once("ESSENTIAL_DIALOG_RESULT ")
                .map(|(_, value)| value)
        })
        .ok_or("Missing QML result")?;
    let mut records: Vec<Value> = serde_json::from_str(line)?;
    need(records.len() == 48, "Expected 48 dialog cases")?;
    need(
        !output.join("mutations.jsonl").exists(),
        "A private provider mutation occurred",
    )?;
    for row in &mut records {
        let capture = PathBuf::from(row["capture"].as_str().ok_or("Capture")?);
        let pixels = ink(&capture, &row["painted"])?;
        row["painted"]["ink"] = json!(pixels);
    }
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"cases":records,"runtimeIpcBytes":runtime_ipc_bytes,
                    "scope":
                        "Production dialog QML painted action labels, text roles and focus reveal; transport adapted"}),
        )?,
    )?;
    Ok(())
}
