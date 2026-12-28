use super::*;

pub(super) fn check_bounds(f: &mut Fixture, preview: &std::path::Path) -> Result<()> {
    let bounds: Value = serde_json::from_str(&f.ipc(preview, "preview", "bounds")?)?;
    let (x, y, w, h) = (
        bounds["x"].as_f64().ok_or("x")?,
        bounds["y"].as_f64().ok_or("y")?,
        bounds["width"].as_f64().ok_or("width")?,
        bounds["height"].as_f64().ok_or("height")?,
    );
    require(
        x >= 0.0
            && y >= 0.0
            && x + bounds["fieldWidth"].as_f64().ok_or("fieldWidth")? <= w
            && y + bounds["fieldHeight"].as_f64().ok_or("fieldHeight")? <= h,
        format!("Password outside display: {bounds}"),
    )?;
    Ok(())
}

pub(super) fn preview(
    out: &Path,
    assets: &std::path::Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
) -> Result<(PathBuf, usize)> {
    f.env.remove("GREETD_SOCK");
    let preview = assets.join("auth/preview.qml");
    fs::write(&preview, include_str!("../preview.qml"))?;
    let preview_child = f.launch(&["quickshell", "-p", &path(&preview)], "preview")?;
    thread::sleep(Duration::from_secs(1));
    require(
        f.children[preview_child].try_wait()?.is_none(),
        "Lock preview exited",
    )?;
    f.screenshot("lock-preview.png")?;
    let changed = same_layout(&out.join("login.png"), &out.join("lock-preview.png"))?;
    require(
        changed < 1500,
        format!("Login/lock layout changed at {changed} pixels"),
    )?;
    checks.push("shared login/lock layout pixel comparison");
    Ok((preview, preview_child))
}

pub(super) fn states(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    preview: &std::path::Path,
) -> Result<()> {
    for (method, label) in [
        (
            "presentationSemantics",
            "authentication identity and errors render literally with named input and bounded clock",
        ),
        (
            "secretRetention",
            "authentication view clears responses across busy masking and visibility transitions",
        ),
        (
            "passwordReveal",
            "show-password control reveals and conceals input and resets after submission",
        ),
    ] {
        require(
            f.ipc(preview, "preview", method)? == "true",
            format!("{method} failed"),
        )?;
        checks.push(label);
    }
    f.ipc(preview, "preview", "power")?;
    thread::sleep(Duration::from_millis(300));
    f.screenshot("power-menu.png")?;
    f.call(&["wtype", "-s", "300", "-k", "Escape"])?;
    thread::sleep(Duration::from_millis(200));
    Ok(())
}

pub(super) fn resolutions(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    preview: &std::path::Path,
    preview_child: usize,
) -> Result<()> {
    for (width, height, scale) in [
        (800, 600, 1),
        (1280, 720, 1),
        (2560, 1440, 2),
        (600, 400, 1),
    ] {
        f.call(&[
            "swaymsg",
            &format!("output HEADLESS-1 resolution {width}x{height} scale {scale}"),
        ])?;
        thread::sleep(Duration::from_millis(500));
        preview::check_bounds(f, preview)?;
        f.screenshot(&format!("preview-{width}x{height}-{scale}.png"))?;
    }
    checks.push("password controls remain visible at four display sizes/scales");
    f.call(&["swaymsg", "output HEADLESS-1 resolution 1920x1080 scale 1"])?;
    f.stop(preview_child)?;
    f.call(&["swaymsg", "create_output"])?;
    checks.push("authentication lock tested with two outputs");
    Ok(())
}
