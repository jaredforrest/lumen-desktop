use super::*;

pub(super) fn environment(
    options: &Options,
) -> Result<(BTreeMap<String, String>, PathBuf, PathBuf)> {
    fs::create_dir(&options.output)?;
    let mut env = env::vars().collect::<BTreeMap<_, _>>();
    let launcher_output = Command::new(&options.launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(&env)
        .output()?;
    require(
        launcher_output.status.success(),
        "Launcher environment failed",
    )?;
    for part in launcher_output.stdout.split(|byte| *byte == 0) {
        if let Some(index) = part.iter().position(|byte| *byte == b'=') {
            let key = String::from_utf8(part[..index].to_vec())?;
            if [
                "PATH",
                "QT_PLUGIN_PATH",
                "QML_IMPORT_PATH",
                "GLOBAL_MENU_PYTHON",
                "LUMEN_FILES_BIN",
                "LUMEN_DESKTOP_ASSETS",
            ]
            .contains(&key.as_str())
            {
                env.insert(key, String::from_utf8(part[index + 1..].to_vec())?);
            }
        }
    }
    let assets = options.assets.clone().unwrap_or_else(|| {
        PathBuf::from(env.get("LUMEN_DESKTOP_ASSETS").cloned().unwrap_or_default()).join("shell")
    });
    require(
        assets.join("FolderStack.qml").exists(),
        "Packaged shell assets required",
    )?;
    let root = PathBuf::from(env.get("XDG_RUNTIME_DIR").ok_or("Missing runtime")?);
    Ok((env, assets, root))
}

pub(super) fn configure(options: &Options, env: &mut BTreeMap<String, String>) -> Result<()> {
    for (key, path) in [
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
    ] {
        let value = options.output.join(path);
        fs::create_dir_all(&value)?;
        env.insert(key.into(), value.display().to_string());
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_IM_MODULE", "compose"),
        ("GDK_BACKEND", "wayland"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        env.insert(key.into(), value.into());
    }
    for key in [
        "AT_SPI_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
    ] {
        env.remove(key);
    }
    Ok(())
}

pub(super) fn fonts(options: &Options, env: &mut BTreeMap<String, String>) -> Result<()> {
    let font = Command::new("fc-match")
        .args(["Interlude Variable", "-f", "%{file}"])
        .output()?;
    require(font.status.success(), "Font lookup failed")?;
    let font_path = PathBuf::from(String::from_utf8(font.stdout)?.trim());
    let font_conf = options.output.join("fonts.conf");
    fs::write(
        &font_conf,
        format!(
            "<fontconfig><include>/etc/fonts/fonts.conf</include><dir>{}</dir></fontconfig>",
            font_path.parent().ok_or("Font has no parent")?.display()
        ),
    )?;
    env.insert("FONTCONFIG_FILE".into(), font_conf.display().to_string());
    fs::create_dir_all(options.output.join("state/lumen-desktop/session"))?;
    Ok(())
}

pub(super) fn assets(
    options: &Options,
    assets: &std::path::Path,
) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let docs = options.output.join("home/Downloads");
    fs::create_dir_all(&docs)?;
    for index in 0..20 {
        fs::write(docs.join(format!("file-{index}.txt")), "synthetic")?;
    }
    let qml = options.output.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../fixture.qml").replace("@ASSETS@", &assets.display().to_string()),
    )?;
    let sway_config = options.output.join("sway.conf");
    fs::write(
        &sway_config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    Ok((docs, qml, sway_config))
}
