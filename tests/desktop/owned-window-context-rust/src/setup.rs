use super::shell::*;
use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let out = &options.output;
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let mut vars = environment(&options)?;
    verify_bus(&vars)?;
    let (folder, document) = documents(&vars)?;
    let qml = prepare_shell(out, &vars, &options, &folder, &document)?;
    let _sway = start_sway(out, &options, &mut vars, &runtime)?;
    let quickshell = resolve("quickshell", &vars)?;
    let _shell = Managed::launch(
        &quickshell,
        &["-p", &qml.display().to_string()],
        &vars,
        &out.join("shell.log"),
    )?;
    wait("Files ready", || {
        let v = state(&qml, out, &vars)?;
        Ok(ready(&v, "ready").then_some(()))
    })?;
    checks::verify(&qml, out, &vars, options.full_shell)
}
fn environment(options: &Options) -> Result<Environment> {
    let mut vars = launcher_environment(&options.launcher)?;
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
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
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
    Ok(vars)
}
fn verify_bus(vars: &Environment) -> Result<()> {
    let dbus_send = resolve("dbus-send", &vars)?;
    let activatable = command(
        &dbus_send,
        &[
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.ListActivatableNames",
        ],
        &vars,
    )?;
    require(
        !activatable.contains("org.freedesktop.portal"),
        "Private bus unexpectedly activates portals",
    )?;
    Ok(())
}
fn start_sway(
    out: &Path,
    options: &Options,
    vars: &mut Environment,
    runtime: &Path,
) -> Result<Managed> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfocus_follows_mouse no\nfor_window [all] floating \
            enable\n",
    )?;
    let _sway = Managed::launch(
        &options.sway,
        &["--unsupported-gpu", "-c", &config.display().to_string()],
        &vars,
        &out.join("sway.log"),
    )?;
    let socket = wait("private compositor", || {
        first_file(&runtime, "sway-ipc.", "")
    })?;
    vars.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("private display", || {
        first_file(&runtime, "wayland-", ".lock")
    })?;
    vars.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display name missing")?
            .to_string_lossy()
            .into(),
    );
    Ok(_sway)
}
