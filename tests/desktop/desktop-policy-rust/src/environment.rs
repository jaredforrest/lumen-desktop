use super::*;
type Vars = BTreeMap<String, String>;
pub(super) fn prepare(opt: &Options, root: &Private) -> Result<Vars> {
    let mut vars = launcher_env(&opt.launcher)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
    ] {
        let value = root.0.join(key);
        fs::create_dir_all(&value)?;
        fs::set_permissions(&value, fs::Permissions::from_mode(0o700))?;
        vars.insert(key.into(), path(&value));
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        vars.insert(key.into(), value.into());
    }
    if scenarios::lookup(&opt.scenario)?.single_output {
        vars.insert("WLR_HEADLESS_OUTPUTS".into(), "1".into());
    }
    configure_paths(opt, &mut vars)?;
    Ok(vars)
}
fn configure_paths(opt: &Options, vars: &mut Vars) -> Result<()> {
    if let Some(font_config) = &opt.font_config {
        need(
            font_config.starts_with("/nix/store") && font_config.is_file(),
            "Pinned font configuration required",
        )?;
        vars.insert("FONTCONFIG_FILE".into(), path(font_config));
    }
    if let Some(driver) = &opt.software_driver {
        need(
            driver.starts_with("/nix/store")
                && driver.join("lib/dri").is_dir()
                && driver
                    .join("share/glvnd/egl_vendor.d/50_mesa.json")
                    .is_file(),
            "--software-driver requires the immutable Mesa package directory",
        )?;
        // An explicit pinned software device must not also request a generic device override.
        vars.remove("LIBGL_ALWAYS_SOFTWARE");
        vars.insert("LIBGL_DRIVERS_PATH".into(), path(&driver.join("lib/dri")));
        vars.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            path(&driver.join("share/glvnd/egl_vendor.d/50_mesa.json")),
        );
        vars.insert("MESA_LOADER_DRIVER_OVERRIDE".into(), "llvmpipe".into());
    }
    Ok(())
}
