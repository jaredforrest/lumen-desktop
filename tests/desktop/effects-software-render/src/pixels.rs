use super::*;

fn pixel(image: &RgbImage, x: i64, y: i64) -> Result<[u8; 3]> {
    if x < 0 || y < 0 || x as u32 >= image.width() || y as u32 >= image.height() {
        return Err(format!("Pixel ({x}, {y}) lies outside screenshot").into());
    }
    Ok(image.get_pixel(x as u32, y as u32).0)
}

pub(super) fn bounds(env: &Environment, swaymsg: &std::path::Path) -> Result<(i64, i64, i64)> {
    let rect = window(swaymsg, env)?.ok_or("FX window disappeared")?["rect"].clone();
    let (x, y, width, height) = (
        rect["x"].as_i64().ok_or("No rect x")?,
        rect["y"].as_i64().ok_or("No rect y")?,
        rect["width"].as_i64().ok_or("No rect width")?,
        rect["height"].as_i64().ok_or("No rect height")?,
    );
    if width < 350 || height < 250 {
        return Err(format!("Unexpected FX window rect: {rect}").into());
    }
    Ok((x, y, height))
}

pub(super) fn capture(
    args: &Args,
    env: &Environment,
    conf: &std::path::Path,
    initial: &'static str,
    swaymsg: &std::path::Path,
) -> Result<()> {
    call(
        Path::new("grim"),
        &[args
            .output
            .join("square.png")
            .to_str()
            .ok_or("Non-UTF8 output path")?],
        env,
    )?;
    fs::write(conf, initial.replace("corner_radius 0", "corner_radius 32"))?;
    ipc(swaymsg, "reload", env)?;
    thread::sleep(Duration::from_millis(300));
    call(
        Path::new("grim"),
        &[args
            .output
            .join("rounded.png")
            .to_str()
            .ok_or("Non-UTF8 output path")?],
        env,
    )?;
    Ok(())
}

pub(super) fn compare(args: &Args, x: i64, y: i64, height: i64) -> Result<()> {
    let square = image::open(args.output.join("square.png"))?.to_rgb8();
    let rounded = image::open(args.output.join("rounded.png"))?.to_rgb8();
    let corner = (x + 1, y + height - 2);
    let interior = (x + 80, y + height - 30);
    if pixel(&square, corner.0, corner.1)? != [255, 0, 0]
        || pixel(&rounded, corner.0, corner.1)? != [0, 0, 0]
        || pixel(&square, interior.0, interior.1)? != [255, 0, 0]
        || pixel(&rounded, interior.0, interior.1)? != [255, 0, 0]
    {
        return Err(format!(
            "Software FX corner/interior pixels differ: corner {corner:?}, interior {interior:?}"
        )
        .into());
    }
    Ok(())
}

pub(super) fn verify_renderer(args: &Args) -> Result<()> {
    let log = fs::read_to_string(args.output.join("sway.log"))?;
    let proofs = [
        "Using software rendering",
        "Creating scenefx FX renderer",
        "FX RENDERER: Shaders Initialized Successfully",
        "Created GL FBO for buffer",
        "Trying udmabuf allocator",
    ];
    for proof in proofs {
        if !log.contains(proof) {
            return Err(format!("Missing compositor proof: {proof}").into());
        }
    }
    if !log.contains("GL renderer: llvmpipe") && !log.contains("GL renderer: softpipe") {
        return Err("Compositor did not report a software GL renderer".into());
    }
    let result = json!({"passed": true, "allocator": "udmabuf", "noRenderDevices": no_render_devices()?,
            "checks": [proofs[0], proofs[1], proofs[2], proofs[3], proofs[4],
                "Actual corner effect changes corner pixels and preserves interior pixels"]});
    fs::write(
        args.output.join("result.json"),
        serde_json::to_string_pretty(&result)?,
    )?;
    println!("{}", args.output.join("result.json").display());
    Ok(())
}
