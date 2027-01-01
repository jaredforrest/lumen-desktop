use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;

pub(super) fn environment(opt: &Options) -> Result<(BTreeMap<String, String>, PathBuf)> {
    let mut vars = renderer::prepare(opt)?;
    for (key, value) in [
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
        ("GSETTINGS_BACKEND", "memory"),
        (
            "LUMEN_COMPOSITOR_EFFECTS",
            if opt.effects { "1" } else { "0" },
        ),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
    ] {
        vars.remove(key);
    }
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Private runtime missing")?,
    );
    Ok((vars, runtime))
}

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join("share/lumen-media-control-fixture");
    let qml = opt.output.join("shell.qml");
    fs::copy(package.join("fixture.qml"), &qml)?;
    vars.insert(
        "LUMEN_MPRIS_CALLS".into(),
        opt.output.join("calls.jsonl").display().to_string(),
    );
    let out = opt.output.clone();
    Ok(Driver {
        opt,
        vars,
        runtime,
        out,
        qml,
        processes: Vec::new(),
        pointer: None,
    })
}
#[path = "../../fixture-support/controls/renderer.rs"]
mod renderer;
