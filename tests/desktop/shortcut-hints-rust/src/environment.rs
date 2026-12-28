use super::*;
pub(super) fn environment(options: &Options) -> Result<Environment> {
    fs::create_dir(&options.output)?;
    let mut envs = launcher_environment(&options.launcher, &env::vars().collect())?;
    for (name, value) in [
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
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
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        envs.insert(name.into(), value.into());
    }
    for key in ["WAYLAND_DISPLAY", "SWAYSOCK", "DISPLAY"] {
        envs.remove(key);
    }
    Ok(envs)
}
pub(super) fn graphics(options: &Options, envs: &mut Environment) -> Result<()> {
    if let Some(font) = &options.fontconfig {
        require(
            font.is_file() && font.starts_with("/nix/store"),
            "Immutable font configuration required",
        )?;
        envs.insert("FONTCONFIG_FILE".into(), font.display().to_string());
    }
    if let Some(driver) = &options.software_driver {
        let driver = fs::canonicalize(driver)?;
        require(
            driver.starts_with("/nix/store")
                && driver.join("lib/dri").is_dir()
                && driver
                    .join("share/glvnd/egl_vendor.d/50_mesa.json")
                    .is_file(),
            "Immutable Mesa package directory required",
        )?;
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
        envs.remove("LIBGL_ALWAYS_SOFTWARE");
    }
    Ok(())
}
pub(super) fn compositor(
    options: &Options,
    config: &Path,
    children: &mut Children,
    envs: &mut Environment,
) -> Result<()> {
    children.launch(
        options.sway.to_str().ok_or("Invalid Sway path")?,
        &[
            "--unsupported-gpu",
            "-d",
            "-c",
            config.to_str().ok_or("Invalid config")?,
        ],
        envs,
        &options.output.join("sway.log"),
    )?;
    let runtime = Path::new(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    let socket = wait("private compositor socket", || {
        first_match(runtime, "sway-ipc")
    })?;
    let wayland = wait("private Wayland display", || first_wayland(runtime))?;
    envs.insert("SWAYSOCK".into(), socket.display().to_string());
    envs.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
pub(super) fn replacement(
    options: &Options,
    previous_runtime: &Path,
    config: &Path,
    envs: &mut Environment,
) -> Result<(PathBuf, Children)> {
    let second_runtime = second_session_runtime(previous_runtime)?;
    envs.insert(
        "XDG_RUNTIME_DIR".into(),
        second_runtime.display().to_string(),
    );
    envs.remove("SWAYSOCK");
    envs.remove("WAYLAND_DISPLAY");
    let mut second = Children(Vec::new());
    second.launch(
        options.sway.to_str().ok_or("Sway")?,
        &[
            "--unsupported-gpu",
            "-d",
            "-c",
            config.to_str().ok_or("Config")?,
        ],
        envs,
        &options.output.join("sway-session2.log"),
    )?;
    let second_socket = wait("Second actual compositor socket", || {
        first_match(&second_runtime, "sway-ipc")
    })?;
    envs.insert("SWAYSOCK".into(), second_socket.display().to_string());
    Ok((second_runtime, second))
}
