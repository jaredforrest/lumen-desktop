use super::*;

pub(super) fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    fs::create_dir(&options.output)?;
    let mut envs = launcher_environment(&options.launcher)?;
    for (k, v) in [
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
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
        envs.insert(k.into(), v.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(key);
    }
    if options.effects {
        for (k, v) in [
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ] {
            envs.insert(k.into(), v.into());
        }
        envs.remove("LIBGL_ALWAYS_SOFTWARE");
    }
    Ok(envs)
}

pub(super) fn seed(envs: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>> {
    let home = PathBuf::from(envs.get("HOME").ok_or("Home missing")?);
    let mut folders = BTreeMap::new();
    for name in ["First", "Second", "Third"] {
        let folder = home.join(name);
        fs::create_dir(&folder)?;
        fs::write(
            folder.join("selected.txt"),
            format!("unchanged fixture {name}"),
        )?;
        folders.insert(name.into(), folder.display().to_string());
    }
    Ok(folders)
}

pub(super) fn assets(
    options: &Options,
    envs: &mut BTreeMap<String, String>,
    folders: &BTreeMap<String, String>,
) -> Result<PathBuf> {
    let repo = env::current_dir()?;
    let palette: Value = serde_json::from_slice(&fs::read(
        repo.join("res/lumen-desktop/appearance/palette.json"),
    )?)?;
    let appearance = options.output.join("appearance.json");
    fs::write(
        &appearance,
        json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}).to_string(),
    )?;
    envs.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    copy_tree(
        &repo.join("res/lumen-desktop"),
        &options.output.join("assets"),
    )?;
    let qml = options.output.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../fixture.qml")
            .replace("__PATHS__", &serde_json::to_string(folders)?)
            .replace(
                "persistViewPreferences:false",
                if options.split_panes {
                    "persistViewPreferences:true"
                } else {
                    "persistViewPreferences:false"
                },
            )
            .replace(
                "service:service;visible:true}",
                if options.split_panes {
                    "service:service;visible:true;implicitWidth:1200}"
                } else {
                    "service:service;visible:true}"
                },
            ),
    )?;
    Ok(qml)
}

pub(super) fn compositor(
    options: &Options,
    runtime: &std::path::Path,
    fixture: &mut Fixture,
    children: &mut Children,
) -> Result<()> {
    let config = fixture.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    children.launch(
        options.sway.to_str().ok_or("Sway path invalid")?,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Config path invalid")?,
        ],
        &fixture.envs,
        &fixture.out.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway socket", || first_match(runtime, "sway-ipc"))?;
    let display = wait("Wayland display", || first_wayland(runtime))?;
    fixture
        .envs
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.envs.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}

pub(super) fn launch(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<usize> {
    children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    wait("Files ready", || {
        Ok(fixture
            .state()
            .ok()
            .filter(|v| v["ready"] == true)
            .map(|_| ()))
    })?;
    fixture.ipc("select", &[])?;
    fixture.invariant()?;
    fixture.screenshot("files-selected.png")?;
    children.launch(
        "wtype",
        &["-s", "60000"],
        &fixture.envs,
        &fixture.out.join("keyboard.log"),
        false,
    )?;
    let pointer = children.launch(
        options.pointer.to_str().ok_or("Pointer path invalid")?,
        &["pointer", "move", "0", "0"],
        &fixture.envs,
        &fixture.out.join("pointer.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(200));
    Ok(pointer)
}
