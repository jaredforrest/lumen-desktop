use super::*;

pub(super) fn launcher(options: &Options) -> Result<(BTreeMap<String, String>, PathBuf)> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    let output = Command::new(&options.launcher)
        .arg("--print-env0")
        .output()?;
    require(output.status.success(), "Launcher environment failed")?;
    for row in output.stdout.split(|byte| *byte == 0) {
        if let Some(index) = row.iter().position(|byte| *byte == b'=') {
            let key = String::from_utf8(row[..index].to_vec())?;
            if [
                "PATH",
                "GLOBAL_MENU_PYTHON",
                "QT_PLUGIN_PATH",
                "QML_IMPORT_PATH",
                "LUMEN_FILE_JOBS_BIN",
                "LUMEN_DESKTOP_ASSETS",
            ]
            .contains(&key.as_str())
            {
                values.insert(key, String::from_utf8(row[index + 1..].to_vec())?);
            }
        }
    }
    let assets = PathBuf::from(
        values
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Missing packaged assets")?,
    )
    .join("shell");
    require(
        assets.join("DesktopFilesSurface.qml").exists(),
        "Missing Desktop Files assets",
    )?;
    Ok((values, assets))
}

pub(super) fn headless(options: &Options, values: &mut BTreeMap<String, String>) -> Result<()> {
    for key in ["CONFIG", "STATE", "DATA", "CACHE"] {
        let folder = options.output.join(key.to_lowercase());
        fs::create_dir_all(&folder)?;
        values.insert(format!("XDG_{key}_HOME"), folder.display().to_string());
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        values.insert(key.into(), value.into());
    }
    for key in ["DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK"] {
        values.remove(key);
    }
    Ok(())
}

pub(super) fn features(options: &Options, values: &mut BTreeMap<String, String>) -> Result<()> {
    if options.effects {
        for (key, value) in [
            ("WLR_RENDERER", "gles2"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe"),
        ] {
            values.insert(key.into(), value.into());
        }
        let driver = Path::new(env!("LUMEN_FIXTURE_SOFTWARE_DRIVER"));
        values.insert(
            "LIBGL_DRIVERS_PATH".into(),
            driver.join("lib/dri").display().to_string(),
        );
        values.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            driver
                .join("share/glvnd/egl_vendor.d/50_mesa.json")
                .display()
                .to_string(),
        );
    }
    if options.scenario.starts_with("files-drag") {
        values.insert(
            "FONTCONFIG_FILE".into(),
            env!("LUMEN_FIXTURE_FONTCONFIG").into(),
        );
    }
    Ok(())
}

pub(super) fn prepare(
    options: &Options,
    runtime: &std::path::Path,
    values: &mut BTreeMap<String, String>,
    assets: &std::path::Path,
) -> Result<PathBuf> {
    let desktop = runtime.join("Desktop");
    fs::create_dir(&desktop)?;
    let config = PathBuf::from(&values["XDG_CONFIG_HOME"]);
    fs::write(
        config.join("user-dirs.dirs"),
        "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n",
    )?;
    let palette: Value = serde_json::from_slice(&fs::read(
        assets
            .parent()
            .ok_or("Asset parent")?
            .join("appearance/palette.json"),
    )?)?;
    let appearance = options.output.join("appearance.json");
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{},
                "desktopPreferences":{"showFiles":true,"fileSort":"name","fileDescending":false}}),
    )?;
    values.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    Ok(desktop)
}
