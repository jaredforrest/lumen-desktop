use super::*;

pub(super) fn sample_point(xf: f64, yf: f64, g: &Value, n: &Value) -> Result<(i64, i64)> {
    let x = round(
        n["rect"]["x"].as_f64().unwrap_or(0.)
            + n["window_rect"]["x"].as_f64().unwrap_or(0.)
            + g["x"].as_f64().ok_or("Image x")?
            + (g["width"].as_f64().ok_or("Image width")?
                - g["paintedWidth"].as_f64().ok_or("painted width")?)
                / 2.
            + g["paintedWidth"].as_f64().ok_or("painted width")? * xf,
    );
    let y = round(
        n["rect"]["y"].as_f64().unwrap_or(0.)
            + n["window_rect"]["y"].as_f64().unwrap_or(0.)
            + g["y"].as_f64().ok_or("Image y")?
            + (g["height"].as_f64().ok_or("Image height")?
                - g["paintedHeight"].as_f64().ok_or("painted height")?)
                / 2.
            + g["paintedHeight"].as_f64().ok_or("painted height")? * yf,
    );
    Ok((x, y))
}

pub(super) fn open(
    t: &mut Test,
    extension: &str,
    orientation: u16,
) -> Result<(PathBuf, Vec<u8>, Value)> {
    let source = oriented(t, extension, orientation)?;
    let before = fs::read(&source)?;
    t.start(&source)?;
    t.begin()?;
    let g = wait("oriented editor Image ready", 12, || {
        let v: Value = serde_json::from_str(&t.ipc("imageGeometry", &[])?)?;
        Ok((v["ready"] == true).then_some(v))
    })?;
    ensure(
        g["autoTransform"] == false,
        "Editor unexpectedly auto-transformed EXIF",
    )?;
    let aspect = g["paintedWidth"].as_f64().ok_or("painted width")?
        / g["paintedHeight"].as_f64().ok_or("painted height")?;
    ensure(
        (aspect - 2.).abs() < 0.01,
        "Editor did not paint raw orientation",
    )?;
    Ok((source, before, g))
}

pub(super) fn verify_corners(t: &mut Test, extension: &str, g: &Value) -> Result<[[u8; 3]; 4]> {
    let n = node(&t.f.tree()?, t.shell, "Quick Look").ok_or("Quick Look node")?;
    let capture = t.f.out.join(format!("oriented-{extension}-editor.png"));
    t.f.capture(&capture, &["-o", "HEADLESS-1"])?;
    let painted = Raster::read(&capture)?;
    let expected = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
    for ((xf, yf), colour) in [(0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)]
        .into_iter()
        .zip(expected)
    {
        let (x, y) = orientation::sample_point(xf, yf, g, &n)?;

        ensure(
            close_colour(painted.pixel(x, y), colour),
            format!("{extension} editor pixel mismatch at {x},{y}"),
        )?;
    }
    Ok(expected)
}

pub(super) fn export(
    t: &mut Test,
    extension: &str,
    source: &std::path::Path,
    expected: [[u8; 3]; 4],
) -> Result<PathBuf> {
    t.click("Add Rectangle")?;
    let export = source.with_file_name(format!("oriented-{extension}.png"));
    t.save_path(&export, false)?;
    wait("oriented PNG saved", 12, || {
        Ok((export.exists() && t.state()?["markup"] == false).then_some(()))
    })?;
    let encoded = Raster::read(&export)?;
    ensure(
        encoded.width == 80 && encoded.height == 40,
        "Oriented export dimensions",
    )?;
    for ((x, y), colour) in [(8, 4), (72, 4), (8, 36), (72, 36)]
        .into_iter()
        .zip(expected)
    {
        ensure(
            close_colour(encoded.pixel(x, y), colour),
            format!("{extension} exported corner mismatch at {x},{y}"),
        )?;
    }
    Ok(export)
}

pub(super) fn verify_file(
    t: &mut Test,
    extension: &str,
    source: &std::path::Path,
    before: &[u8],
    export: &std::path::Path,
) -> Result<()> {
    ensure(fs::read(source)? == *before, "Oriented original changed")?;
    fs::copy(
        export,
        t.f.out.join(export.file_name().ok_or("export filename")?),
    )?;
    t.check(if extension == "jpg" {
        "JPEG EXIF orientation preserves raw painted and exported corners and source bytes"
    } else {
        "WebP EXIF orientation preserves raw painted and exported corners and source bytes"
    });
    Ok(())
}
