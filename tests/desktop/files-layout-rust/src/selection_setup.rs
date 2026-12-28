use super::*;

pub(super) fn environment(options: &Options) -> Result<(BTreeMap<String, String>, PathBuf)> {
    fs::create_dir(&options.output)?;
    let mut envs = launcher_environment(&options.launcher)?;
    let runtime = PathBuf::from(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if options.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
    ] {
        envs.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(key);
    }
    envs.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", runtime.display()),
    );
    envs.insert(
        "PULSE_SERVER".into(),
        format!("unix:{}/no-audio", runtime.display()),
    );
    envs.insert("PIPEWIRE_RUNTIME_DIR".into(), runtime.display().to_string());
    envs.insert("PIPEWIRE_REMOTE".into(), "no-pipewire".into());
    Ok((envs, runtime))
}

pub(super) fn seed(envs: &BTreeMap<String, String>) -> Result<PathBuf> {
    let home = PathBuf::from(envs.get("HOME").ok_or("HOME missing")?);
    let docs = home.join("Documents");
    fs::create_dir(&docs)?;
    for index in 0..160 {
        fs::write(
            docs.join(format!("item-{index:03}.txt")),
            format!("synthetic {index}"),
        )?;
    }
    Ok(docs)
}

pub(super) fn assets(
    options: &Options,
    envs: &mut BTreeMap<String, String>,
    docs: &std::path::Path,
) -> Result<(PathBuf, PathBuf)> {
    let assets_source = PathBuf::from(
        envs.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Installed assets missing")?,
    );
    let assets = options.output.join("assets");
    copy_tree(&assets_source, &assets)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = options.output.join("appearance.json");
    fs::write(
        &appearance,
        json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}).to_string(),
    )?;
    envs.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    let settings = options.output.join("settings.json");
    fs::write(&settings, "{}")?;
    envs.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        settings.display().to_string(),
    );
    let qml = options.output.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../selection.qml").replace(
            "__DOCS__",
            &serde_json::to_string(&docs.display().to_string())?,
        ),
    )?;
    Ok((assets, qml))
}
