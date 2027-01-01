use super::*;
pub(super) fn environment(
    root: &Path,
    runtime: &tempfile::TempDir,
    options: &Options,
    broker: &Path,
) -> Result<Environment> {
    let home = root.join("home");
    fs::create_dir(&home)?;
    let mut envs = env::vars().collect::<BTreeMap<_, _>>();
    for key in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        envs.remove(key);
    }
    for (key, value) in [
        ("HOME", home.display().to_string()),
        ("XDG_RUNTIME_DIR", runtime.path().display().to_string()),
        ("WLR_BACKENDS", "headless".into()),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" }.into(),
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if options.effects { "1" } else { "0" }.into(),
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1".into()),
        ("LIBGL_ALWAYS_SOFTWARE", "1".into()),
        ("WLR_LIBINPUT_NO_DEVICES", "1".into()),
        ("QT_QPA_PLATFORM", "wayland".into()),
        ("QT_QUICK_BACKEND", "software".into()),
        ("QT_QPA_PLATFORMTHEME", "generic".into()),
        ("GDK_BACKEND", "wayland".into()),
        ("QT_ACCESSIBILITY", "0".into()),
        ("NO_AT_BRIDGE", "1".into()),
        ("GTK_A11Y", "none".into()),
    ] {
        envs.insert(key.into(), value);
    }
    effects(&mut envs, options)?;
    paths(&mut envs, root, broker)?;
    Ok(envs)
}
pub(super) fn start(
    (root, runtime): (&Path, &tempfile::TempDir),
    options: &Options,
    (config, qml): (&Path, &Path),
    envs: &mut Environment,
    children: &mut Vec<Child>,
) -> Result<Keyboard> {
    children.push(spawn(
        &options.sway,
        &["--unsupported-gpu", "-c", s(&config)?],
        &envs,
        &root.join("sway.log"),
    )?);
    let socket = wait("Sway socket", || {
        first_match(runtime.path(), "sway-ipc.", ".sock")
    })?;
    envs.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        Ok(fs::read_dir(runtime.path())?
            .filter_map(|row| row.ok().map(|item| item.path()))
            .find(|p| {
                p.file_name().is_some_and(|n| {
                    n.to_string_lossy().starts_with("wayland-")
                        && !n.to_string_lossy().ends_with(".lock")
                })
            }))
    })?;
    envs.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("display name")?
            .to_string_lossy()
            .into_owned(),
    );
    let keyboard = Keyboard::start(
        options.keyboard.as_ref().ok_or("--keyboard required")?,
        &envs,
        &root.join("keyboard.log"),
    )?;
    children.push(spawn(
        Path::new("quickshell"),
        &["-p", s(&qml)?],
        &envs,
        &root.join("shell.log"),
    )?);
    wait("dialog QML", || {
        Ok((state(&qml, &envs)
            .ok()
            .is_some_and(|v| v["phase"] == "closed"))
        .then_some(()))
    })?;
    Ok(keyboard)
}
fn effects(envs: &mut Environment, options: &Options) -> Result<()> {
    if options.effects {
        let driver = options
            .software_driver
            .as_ref()
            .ok_or("Effects require --software-driver")?;
        envs.insert(
            "LIBGL_DRIVERS_PATH".into(),
            driver.join("lib/dri").display().to_string(),
        );
        envs.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            driver
                .join("share/glvnd/egl_vendor.d/50_mesa.json")
                .display()
                .to_string(),
        );
        envs.insert("MESA_LOADER_DRIVER_OVERRIDE".into(), "llvmpipe".into());
    }
    Ok(())
}
fn paths(envs: &mut Environment, root: &Path, broker: &Path) -> Result<()> {
    for name in ["CONFIG", "CACHE", "STATE", "DATA"] {
        let dir = root.join(name.to_lowercase());
        fs::create_dir(&dir)?;
        envs.insert(format!("XDG_{name}_HOME"), dir.display().to_string());
    }
    let bin = root.join("bin");
    fs::create_dir(&bin)?;
    symlink(&broker, bin.join("lumen-application-control"))?;
    envs.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            bin.display(),
            envs.get("PATH").cloned().unwrap_or_default()
        ),
    );
    Ok(())
}
