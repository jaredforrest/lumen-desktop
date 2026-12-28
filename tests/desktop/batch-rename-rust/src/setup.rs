use super::*;

fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}
fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    require(output.status.success(), "Launcher environment failed")?;
    let mut values = BTreeMap::new();
    for row in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|row| !row.is_empty())
    {
        if let Some((name, value)) = std::str::from_utf8(row)?.split_once('=') {
            values.insert(name.to_owned(), value.to_owned());
        }
    }
    Ok(values)
}

pub(super) fn environment(options: &Options) -> Result<(BTreeMap<String, String>, PathBuf)> {
    fs::create_dir(&options.output)?;
    let mut envs = launcher_environment(&options.launcher)?;
    for (name, value) in [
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
        envs.insert(name.into(), value.into());
    }
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(name);
    }
    let runtime = PathBuf::from(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    envs.insert(
        "PULSE_SERVER".into(),
        format!("unix:{}/no-audio", runtime.display()),
    );
    envs.insert("PIPEWIRE_RUNTIME_DIR".into(), runtime.display().to_string());
    envs.insert("PIPEWIRE_REMOTE".into(), "no-pipewire".into());
    Ok((envs, runtime))
}

pub(super) fn prepare(
    options: &Options,
    mut envs: BTreeMap<String, String>,
) -> Result<(Fixture, PathBuf)> {
    let docs = Path::new(envs.get("HOME").ok_or("HOME missing")?).join("Documents");
    fs::create_dir(&docs)?;
    fs::write(docs.join("lower-one.txt"), "one")?;
    fs::write(docs.join("lower-two.txt"), "two")?;
    let assets_source = Path::new(
        envs.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Desktop assets missing")?,
    );
    let assets = options.output.join("assets");
    copy_tree(assets_source, &assets)?;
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
    let qml = options.output.join("shell.qml");
    let escaped = serde_json::to_string(&docs.display().to_string())?;
    fs::write(
        &qml,
        include_str!("../fixture.qml").replace("__DOCS__", &escaped),
    )?;
    let fixture = Fixture {
        envs,
        qml,
        docs,
        out: options.output.clone(),
    };
    Ok((fixture, assets))
}
