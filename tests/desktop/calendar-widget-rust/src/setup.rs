use super::*;

pub(super) fn environment(opt: &Options) -> Result<(BTreeMap<String, String>, PathBuf)> {
    fs::create_dir(&opt.output)?;
    let mut vars = launcher_environment(&opt.launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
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
    ] {
        vars.remove(key);
    }
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Private runtime missing")?,
    );
    Ok((vars, runtime))
}

pub(super) fn appearance(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let source_assets = if let Some(path) = &opt.assets {
        fs::canonicalize(path)?
    } else {
        fs::canonicalize(
            vars.get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Packaged assets missing")?,
        )?
    };
    let assets = opt.output.join("assets");
    copy_tree(&source_assets, &assets)?;
    let palette = read_json(&assets.join("appearance/palette.json"))?;
    let appearance = opt.output.join("appearance.json");
    save_json(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
    )?;
    vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    Ok(())
}

pub(super) fn settings(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<PathBuf> {
    let package = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Executable root missing")?
        .join("share/lumen-calendar-widget-fixture");
    let fixture = package.join("settings_fixture.nu");
    let output = Command::new("nu")
        .arg(&fixture)
        .arg(&opt.output)
        .arg(vars.get("PATH").ok_or("Packaged PATH missing")?)
        .env_clear()
        .envs(&*vars)
        .output()?;
    require(
        output.status.success(),
        format!(
            "Nushell settings fixture failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    let overlay: Value = serde_json::from_slice(&output.stdout)?;
    for key in ["PATH", "LUMEN_NIX_SETTINGS_ACTIVE"] {
        vars.insert(
            key.into(),
            overlay[key]
                .as_str()
                .ok_or("Settings fixture export missing")?
                .into(),
        );
    }
    Ok(package)
}

pub(super) fn mirror(
    opt: &Options,
    vars: &BTreeMap<String, String>,
    package: &std::path::Path,
) -> Result<()> {
    let mirror = opt.output.join("calendar");
    let fixture_events = package.join("fixture_calendar_events.nu");
    let events = Command::new("nu")
        .arg(&fixture_events)
        .arg(&mirror)
        .env_clear()
        .envs(&*vars)
        .output()?;
    require(
        events.status.success(),
        format!(
            "Calendar mirror failed: {}",
            String::from_utf8_lossy(&events.stderr)
        ),
    )?;
    Ok(())
}

pub(super) fn provider(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let real = fs::canonicalize(&opt.calendar_runtime)?;
    require(real.is_file(), "Rust calendar runtime unavailable")?;
    let bin = opt.output.join("bin");
    fs::create_dir_all(&bin)?;
    symlink(env::current_exe()?, bin.join("lumen-calendar"))?;
    vars.insert("LUMEN_CALENDAR_REAL".into(), real.display().to_string());
    vars.insert(
        "LUMEN_CALENDAR_FIXTURE".into(),
        opt.output.display().to_string(),
    );
    vars.insert("LUMEN_CALENDAR_TIMEZONE".into(), "Europe/London".into());
    vars.insert("TZ".into(), "Europe/London".into());
    vars.insert("CALENDAR_DESKTOP_PREFIX".into(), "lumen".into());
    vars.insert("CALENDAR_UID_SUFFIX".into(), "@lumen-desktop.local".into());
    vars.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            bin.display(),
            vars.get("PATH").ok_or("PATH missing")?
        ),
    );
    Ok(())
}

pub(super) fn setup(opt: Options) -> Result<Driver> {
    let (mut vars, runtime) = environment(&opt)?;
    appearance(&opt, &mut vars)?;
    let package = settings(&opt, &mut vars)?;
    mirror(&opt, &vars, &package)?;
    provider(&opt, &mut vars)?;
    let qml = opt.output.join("shell.qml");
    fs::copy(package.join("fixture.qml"), &qml)?;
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
