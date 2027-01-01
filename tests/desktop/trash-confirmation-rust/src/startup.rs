use super::*;
pub(super) fn environment(options: &Options) -> Result<(Environment, PathBuf)> {
    let mut envs = launcher_environment(&options.launcher)?;
    let renderer = if options.effects { "gles2" } else { "pixman" };
    envs.extend(
        [
            ("WLR_BACKENDS", "headless"),
            ("WLR_RENDERER", renderer),
            ("WLR_LIBINPUT_NO_DEVICES", "1"),
            ("QT_QPA_PLATFORM", "wayland"),
            ("QT_QPA_PLATFORMTHEME", "generic"),
            ("QT_QUICK_BACKEND", "software"),
            ("QT_ACCESSIBILITY", "0"),
            ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
            ("NO_AT_BRIDGE", "1"),
            ("GTK_A11Y", "none"),
            ("LUMEN_FILE_SERVICE", "1"),
            ("LUMEN_LAUNCH_SCOPES", "0"),
            ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
            ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
            ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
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
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/inert-system", runtime.display()),
    );
    envs.insert(
        "PULSE_SERVER".into(),
        format!("unix:{}/inert-audio", runtime.display()),
    );
    if options.effects {
        for (name, value) in [
            ("WLR_RENDERER", "gles2"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ] {
            envs.insert(name.into(), value.into());
        }
    }
    Ok((envs, runtime))
}
pub(super) fn appearance(
    options: &Options,
    assets: &Path,
    envs: &mut Environment,
) -> Result<PathBuf> {
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = options.output.join("appearance.json");
    fs::write(
        &appearance,
        json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"textScale":1.5}})
            .to_string(),
    )?;
    envs.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    let qml = options.output.join("shell.qml");
    fs::write(&qml, include_str!("../fixture.qml"))?;
    Ok(qml)
}
pub(super) fn sway(
    fixture: &mut Fixture,
    children: &mut Children,
    options: &Options,
    runtime: &Path,
) -> Result<()> {
    let config = fixture.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1000x760\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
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
    let wayland = wait("Wayland display", || first_wayland(runtime))?;
    fixture
        .envs
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.envs.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
pub(super) fn file_jobs(fixture: &Fixture, children: &mut Children, runtime: &Path) -> Result<()> {
    let file_jobs = fixture
        .envs
        .get("LUMEN_FILE_JOBS_BIN")
        .ok_or("File jobs binary missing")?;
    children.launch(
        file_jobs,
        &["serve"],
        &fixture.envs,
        &fixture.out.join("operations.log"),
        false,
    )?;
    wait("file operations socket", || {
        Ok(runtime
            .join("lumen-file-operations.sock")
            .exists()
            .then_some(()))
    })?;
    Ok(())
}
pub(super) fn input(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<usize> {
    let keyboard_log = fixture.out.join("keyboard.log");
    let pointer_log = fixture.out.join("pointer.log");
    let pointer_binary = options.pointer.to_str().ok_or("Pointer path invalid")?;
    children.launch(
        "wtype",
        &["-s", "60000"],
        &fixture.envs,
        &keyboard_log,
        false,
    )?;
    let pointer = children.launch(
        pointer_binary,
        &["pointer", "move", "0", "0"],
        &fixture.envs,
        &pointer_log,
        true,
    )?;
    thread::sleep(Duration::from_millis(200));
    Ok(pointer)
}
