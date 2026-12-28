use super::*;

pub(super) fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Private Files layout acceptance timed out ({label}): {last}"
            )));
        }
        thread::sleep(Duration::from_millis(80));
    }
}
pub(super) fn first_match(folder: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
        }))
}
pub(super) fn first_wayland(folder: &Path) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with("wayland-") && !name.ends_with(".lock")
            })
        }))
}
pub(super) fn nodes<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, found);
            }
        }
    }
}

pub(super) fn tab_ids(state: &Value) -> Result<Vec<String>> {
    Ok(state["tabs"]
        .as_array()
        .ok_or("Tabs missing")?
        .iter()
        .map(|v| v["id"].as_str().unwrap_or("").to_owned())
        .collect())
}
pub(super) fn screenshot_has_content(path: &Path, rect: &Value) -> Result<bool> {
    let decoder = png::Decoder::new(File::open(path)?);
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    let bpp = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err(fail("Unexpected screenshot colour format")),
    };
    let (x0, y0, x1, y1) = bounds(rect)?;
    let mut sum = [0u64; 3];
    let mut squares = [0u64; 3];
    let mut count = 0u64;
    for y in y0..y1.min(info.height as usize) {
        for x in x0..x1.min(info.width as usize) {
            let i = (y * info.width as usize + x) * bpp;
            for c in 0..3 {
                let pixel = buf[i + c] as u64;
                sum[c] += pixel;
                squares[c] += pixel * pixel;
            }
            count += 1;
        }
    }
    let means = (0..3)
        .map(|c| sum[c] as f64 / count as f64)
        .collect::<Vec<_>>();
    Ok(count > 0
        && means.iter().copied().fold(0.0, f64::max) > 10.0
        && (0..3).any(|c| {
            let mean = means[c];
            let deviation = (squares[c] as f64 / count as f64 - mean * mean)
                .max(0.0)
                .sqrt();
            deviation > 2.0
        }))
}

fn bounds(rect: &Value) -> Result<(usize, usize, usize, usize)> {
    let x0 = (rect["x"].as_i64().ok_or("Window x missing")? + 10).max(0) as usize;
    let y0 = (rect["y"].as_i64().ok_or("Window y missing")? + 70).max(0) as usize;
    let x1 = (rect["x"].as_i64().ok_or("Window x missing")?
        + rect["width"].as_i64().ok_or("Window width missing")?
        - 10)
        .max(0) as usize;
    let y1 = (rect["y"].as_i64().ok_or("Window y missing")?
        + rect["height"].as_i64().ok_or("Window height missing")?
        - 10)
        .max(0) as usize;
    Ok((x0, y0, x1, y1))
}
