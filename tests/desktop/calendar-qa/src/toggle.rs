use super::*;
fn painted_pixels(image: &image::RgbImage, color: &Value) -> Result<usize> {
    let mut expected = [0_i32; 3];
    for (index, channel) in ["r", "g", "b"].iter().enumerate() {
        expected[index] =
            (color[*channel].as_f64().ok_or("missing sample color")? * 255.0).round() as i32;
    }
    Ok(image
        .pixels()
        .filter(|pixel| (0..3).all(|index| (i32::from(pixel[index]) - expected[index]).abs() <= 3))
        .count())
}

pub(super) fn toggle(args: &Args) -> Result<()> {
    let mut session = Session::new(args)?;
    super::compositor::appearance(&session, false)?;
    let ui = session.ui.to_string_lossy().into_owned();
    session.launch("quickshell", &["-p", &ui], "qt")?;
    let mut cases = read_cases(&mut session)?;
    for case in &mut cases {
        check_case(&session, case)?;
    }
    let source = fs::read(args.assets.join("CalendarWindow.qml"))?;
    let result = json!({
        "passed": true,
        "cases": cases,
        "sourceSha256": format!("{:x}", Sha256::digest(source)),
        "scope": "Actual CalendarWindow visibility marks, all five tints in light/dark with both contrast preferences; \
            genuine Qt software frames and unchecked state, not physical-input or reference-exact typography"
    });
    fs::write(
        session.output.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("PASS Calendar visibility marks in four Qt software frames");
    Ok(())
}

fn read_cases(session: &mut Session) -> Result<Vec<Value>> {
    let start = Instant::now();
    let status = loop {
        if let Some(status) = session
            .children
            .last_mut()
            .ok_or("Qt process missing")?
            .try_wait()?
        {
            break status;
        }
        if start.elapsed() >= Duration::from_secs(25) {
            return Err(format!(
                "Calendar toggle Qt timed out; inspect {}",
                session.output.display()
            )
            .into());
        }
        thread::sleep(Duration::from_millis(50));
    };
    let log = fs::read_to_string(session.output.join("qt.log"))?;
    expect(
        status.success() && !log.contains("CALENDAR_TOGGLE_FAILURE"),
        &format!("Calendar toggle QML failed: {log}"),
    )?;
    let marker = "CALENDAR_TOGGLE_RESULT ";
    let record = log
        .lines()
        .find_map(|line| line.split_once(marker).map(|(_, value)| value))
        .ok_or("Calendar toggle result missing")?;
    let cases: Vec<Value> = serde_json::from_str(record)?;
    expect(cases.len() == 4, "Calendar toggle expected four cases")?;
    Ok(cases)
}
fn check_case(session: &Session, case: &mut Value) -> Result<()> {
    let mode = case["mode"].as_str().ok_or("missing mode")?.to_owned();
    let contrast = case["increaseContrast"]
        .as_bool()
        .ok_or("missing contrast")?;
    let capture = PathBuf::from(case["capture"].as_str().ok_or("missing capture")?);
    let image = image::open(&capture)?.to_rgb8();
    for (index, sample) in case["samples"]
        .as_array_mut()
        .ok_or("missing samples")?
        .iter_mut()
        .enumerate()
    {
        let crop = crop(&image, sample)?;
        crop.save(
            session
                .output
                .join(format!("{mode}-{contrast}-{index}-mark.png")),
        )?;
        let ink = painted_pixels(&crop, &sample["foreground"])?;
        let fill = painted_pixels(&crop, &sample["fill"])?;
        sample["paintedInk"] = json!(ink);
        sample["paintedFill"] = json!(fill);
        expect(
            ink >= 1 && fill >= 12,
            &format!("Calendar mark lacks painted colors: {sample}"),
        )?;
    }
    Ok(())
}
fn crop(image: &image::RgbImage, sample: &Value) -> Result<image::RgbImage> {
    let rect = &sample["rect"];
    let x = (rect["x"].as_f64().ok_or("missing x")? * 2.0).round() as u32;
    let y = (rect["y"].as_f64().ok_or("missing y")? * 2.0).round() as u32;
    let right = ((rect["x"].as_f64().ok_or("missing x")?
        + rect["width"].as_f64().ok_or("missing width")?)
        * 2.0)
        .round() as u32;
    let bottom = ((rect["y"].as_f64().ok_or("missing y")?
        + rect["height"].as_f64().ok_or("missing height")?)
        * 2.0)
        .round() as u32;
    expect(
        right > x && bottom > y && right <= image.width() && bottom <= image.height(),
        "Calendar mark crop outside frame",
    )?;
    let crop = image::imageops::crop_imm(image, x, y, right - x, bottom - y).to_image();
    Ok(crop)
}
