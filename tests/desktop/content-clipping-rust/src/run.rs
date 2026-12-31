use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    let mut fixture = Fixture::new(options)?;
    fixture.start()?;
    let title = "System Settings";
    let initial = fixture.window(title)?.ok_or("Settings window missing")?;
    let identity = integer(&initial["id"])?;
    let frame_radius = if fixture.options.effects { 12.0 } else { 0.0 };
    let mut records = Vec::<Value>::new();
    cases(&mut fixture, &title, identity, frame_radius, &mut records)?;
    let fit_proof = fixture.fit_proof(identity)?;
    let close_point = close(&mut fixture, &title)?;
    let source = fixture.call(
        "git",
        &[
            "-C",
            fixture.options.source.to_str().ok_or("Source path")?,
            "rev-parse",
            "HEAD",
        ],
    )?;
    let result = json!({"passed":true,"cases":records,"source":source,"fixtureSha256":hash(include_bytes!("main.rs")),
            "closePoint":close_point,"closePassed":true,"fitProof":fit_proof,
        "launcher":fixture.options.launcher.display().to_string(),
            "compositor":fixture.options.sway.display().to_string(),
            "pointer":fixture.options.pointer.display().to_string(),
        "backend":fixture.options.backend,"nativeFrame":if fixture.options.native_frame{"on"}
        else{"off"},"effects":fixture.options.effects,"assetsSha256":asset_hashes(&fixture.assets)?});
    save(&fixture.options.output.join("result.json"), &result)?;
    println!(
        "PASS native content clipping {} {} {}",
        if fixture.options.effects {
            "effects"
        } else {
            "basic"
        },
        fixture.options.backend,
        if fixture.options.native_frame {
            "on"
        } else {
            "off"
        }
    );
    Ok(())
}
fn cases(
    fixture: &mut Fixture,
    title: &str,
    identity: i64,
    frame_radius: f64,
    records: &mut Vec<Value>,
) -> Result<()> {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        fixture.ipc(&format!("output HEADLESS-1 scale {scale}"))?;
        for (width, height) in [(790, 520), (520, 360)] {
            resize(fixture, title, identity, width, height)?;
            for bottom in [false, true] {
                records.push(fixture.record_case(
                    scale,
                    width,
                    height,
                    bottom,
                    identity,
                    frame_radius,
                )?);
            }
        }
    }
    Ok(())
}
fn resize(
    fixture: &mut Fixture,
    title: &str,
    identity: i64,
    width: i64,
    height: i64,
) -> Result<()> {
    let before = fixture.window(title)?.ok_or("Settings window missing")?;
    let padding_width =
        integer(&before["rect"]["width"])? - integer(&before["window_rect"]["width"])?;
    let padding_height = integer(&before["rect"]["height"])?
        + integer(&before["deco_rect"]["height"])?
        - integer(&before["window_rect"]["height"])?;
    fixture.ipc(&format!(
        "[con_id={identity}] resize set width {} px height {} px",
        width + padding_width,
        height + padding_height
    ))?;
    fixture.ipc(&format!("[con_id={identity}] move position center"))?;
    wait("window client size", || {
        let state = fixture.state()?;
        Ok((state["width"] == width && state["height"] == height).then_some(()))
    })?;
    Ok(())
}
fn close(fixture: &mut Fixture, title: &str) -> Result<Vec<f64>> {
    let current = fixture
        .window(title)?
        .ok_or("Settings window missing before close")?;
    let status = fixture.state()?;
    let box_rect = &current["rect"];
    let client = &current["window_rect"];
    let close_point = if fixture.options.native_frame {
        vec![
            number(&box_rect["x"])? + 20.0,
            number(&box_rect["y"])? - number(&current["deco_rect"]["height"])? / 2.0,
        ]
    } else {
        let button = &status["closeControl"];
        require(!button.is_null(), "Close control missing")?;
        vec![
            number(&box_rect["x"])?
                + number(&client["x"])?
                + number(&button["x"])?
                + number(&button["width"])? / 2.0,
            number(&box_rect["y"])?
                + number(&client["y"])?
                + number(&button["y"])?
                + number(&button["height"])? / 2.0,
        ]
    };
    fixture.click(close_point[0], close_point[1])?;
    wait("close settings window", || {
        Ok(fixture.window(title)?.is_none().then_some(()))
    })?;
    Ok(close_point)
}
