use super::*;

pub(super) fn compositor(f: &mut Fixture) -> Result<()> {
    let config = f.out.join("test.conf");
    let sway = s(&f.sway);
    f.launch(
        &sway,
        &["--unsupported-gpu", "-c", &s(&config)],
        "nested-sway.log",
        false,
    )?;
    let runtime = PathBuf::from(&f.env["XDG_RUNTIME_DIR"]);
    let sock = wait("Sway socket", || {
        Ok(matching(&runtime, "sway-ipc.", ".lock"))
    })?;
    f.env.insert("SWAYSOCK".into(), s(&sock));
    wait("native compositor", || {
        Ok((serde_json::from_str::<Value>(&f.call("swaymsg",&["-t","get_version","-r"])?)?
                    ["native_window_controls"]==true).then_some(()))
    })?;
    f.ipc("lumen_window margins disable")?;
    let wayland = wait("Wayland socket", || {
        Ok(matching(&runtime, "wayland-", ".lock"))
    })?;
    f.env.insert(
        "WAYLAND_DISPLAY".into(),
        wayland.file_name().unwrap().to_string_lossy().into_owned(),
    );
    Ok(())
}

pub(super) fn open(f: &mut Fixture) -> Result<String> {
    let sleeper = s(&env::current_exe()?);
    f.launch(
        "foot",
        &["--title=Frame Test", &sleeper, "--sleep"],
        "foot.log",
        false,
    )?;
    let first = f.wait_named("Frame Test")?;
    ensure(
        number(&first["deco_rect"], "height")? == 32,
        format!("Native frame height: {first}"),
    )?;
    f.ipc("seat seat0 cursor set 110 16")?;
    f.grim("native-frame.png")?;
    f.buttons("native-frame.png", &first, 1)?;
    Ok(sleeper)
}

pub(super) fn scale(f: &mut Fixture) -> Result<()> {
    f.ipc("seat seat0 cursor set 20 16")?;
    f.ipc("seat seat0 cursor press button1")?;
    f.ipc("seat seat0 cursor set 110 16")?;
    f.ipc("seat seat0 cursor release button1")?;
    f.named("Frame Test")?;
    f.ipc("output HEADLESS-1 resolution 2560x1800 scale 2")?;
    f.grim("native-frame-2x.png")?;
    f.buttons("native-frame-2x.png", &f.named("Frame Test")?, 2)?;
    f.ipc("output HEADLESS-1 resolution 1280x900 scale 1")?;
    Ok(())
}

pub(super) fn placements(f: &mut Fixture) -> Result<Value> {
    let original = f.named("Frame Test")?;
    for (action, expected) in [
        ("left", [0, 0, 640, 900]),
        ("right", [640, 0, 640, 900]),
        ("top", [0, 0, 1280, 450]),
        ("bottom", [0, 450, 1280, 450]),
        ("top-left", [0, 0, 640, 450]),
        ("top-right", [640, 0, 640, 450]),
        ("bottom-left", [0, 450, 640, 450]),
        ("bottom-right", [640, 450, 640, 450]),
    ] {
        f.ipc(&format!("[title=\"^Frame Test$\"] lumen_window {action}"))?;
        let placed = f.named("Frame Test")?;
        let r = &placed["rect"];
        let dh = number(&placed["deco_rect"], "height")?;
        let actual = [
            number(r, "x")?,
            number(r, "y")? - dh,
            number(r, "width")?,
            number(r, "height")? + dh,
        ];
        ensure(
            actual == expected,
            format!("{action} placed {actual:?}, expected {expected:?}"),
        )?;
        f.ipc(&format!("[title=\"^Frame Test$\"] lumen_window {action}"))?;
        ensure(
            f.named("Frame Test")?["rect"] == placed["rect"],
            format!("{action} not idempotent"),
        )?;
    }
    Ok(original)
}

pub(super) fn restore(f: &mut Fixture, original: &Value) -> Result<()> {
    for _ in 0..2 {
        f.ipc("[title=\"^Frame Test$\"] lumen_window restore")?;
        ensure(
            f.named("Frame Test")?["rect"] == original["rect"],
            "Original placement not restored",
        )?;
    }
    Ok(())
}
