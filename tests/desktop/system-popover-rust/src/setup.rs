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
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "1"),
        (
            "LUMEN_UNIFIED_OWNED_HEADERS",
            if opt.native_frame { "0" } else { "1" },
        ),
        (
            "LUMEN_COMPOSITOR_EFFECTS",
            if opt.effects { "1" } else { "0" },
        ),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    let runtime = PathBuf::from(vars.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    Ok((vars, runtime))
}

pub(super) fn assets(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<PathBuf> {
    let source = if let Some(assets) = &opt.assets {
        fs::canonicalize(assets)?
    } else {
        fs::canonicalize(vars.get("LUMEN_DESKTOP_ASSETS").ok_or("Assets missing")?)?
    };
    let copied_assets = opt.output.join("assets");
    copy_tree(&source, &copied_assets)?;
    let palette = read_json(&copied_assets.join("appearance/palette.json"))?;
    let appearance = opt.output.join("appearance.json");
    save_json(
        &appearance,
        &json!({
            "font":palette["font"],"palette":palette[&opt.theme],
            "preferences":{"mode":opt.theme,"reduceMotion":true,"textScale":1.5}
        }),
    )?;
    vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    Ok(copied_assets)
}

pub(super) fn helpers(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let bin = opt.output.join("bin");
    fs::create_dir(&bin)?;
    let exe = env::current_exe()?;
    symlink(&exe, bin.join("lumen-calendar"))?;
    let notifications = bin.join("lumen-notification-helper");
    symlink(&exe, &notifications)?;
    vars.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            bin.display(),
            vars.get("PATH").ok_or("PATH missing")?
        ),
    );
    vars.insert(
        "LUMEN_NOTIFICATION_HELPER".into(),
        notifications.display().to_string(),
    );
    vars.insert(
        "LUMEN_MPRIS_CALLS".into(),
        opt.output.join("media-calls.jsonl").display().to_string(),
    );
    Ok(())
}

pub(super) fn audit(fixture: &std::path::Path) -> Result<()> {
    let menu = fixture.join("MenuBar.qml");
    let text = fs::read_to_string(&menu)?;
    require(
        text.contains("id: dismiss"),
        "Menu dismiss audit anchor missing",
    )?;
    fs::write(&menu,text.replacen("id: dismiss",
        "id: dismiss;Component.onCompleted:bar.shell.auditWindows=bar.shell.auditWindows.concat([dismiss])",1))?;
    let shell = fixture.join("shell.qml");
    let mut text = fs::read_to_string(&shell)?;
    let end = text.rfind('}').ok_or("Shell closing brace missing")?;
    text.truncate(end);
    text.push_str(include_str!("../audit.fragment.qml"));
    text.push_str("}\n");
    fs::write(&shell, text)?;
    Ok(())
}
