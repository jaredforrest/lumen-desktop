use super::*;

fn immutable(path: &Path) -> Result<PathBuf> {
    let path = fs::canonicalize(path)?;
    require(
        path.starts_with("/nix/store") && path.is_file(),
        "Pinned executable required",
    )?;
    Ok(path)
}
pub(super) fn program(name: &str, values: &BTreeMap<String, String>) -> Result<PathBuf> {
    let path = values.get("PATH").ok_or("Packaged PATH missing")?;
    for directory in env::split_paths(&OsString::from(path)) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            immutable(&candidate)?;
            return Ok(candidate);
        }
    }
    Err(fail(format!("{name} unavailable in packaged PATH")))
}
fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher).arg("--print-env0").output()?;
    require(
        result.status.success(),
        "Packaged shell did not print environment",
    )?;
    let mut values = BTreeMap::new();
    for part in result
        .stdout
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let text = std::str::from_utf8(part)?;
        if let Some((key, value)) = text.split_once('=') {
            values.insert(key.into(), value.into());
        }
    }
    require(values.contains_key("PATH"), "Packaged shell omitted PATH")?;
    Ok(values)
}

pub(super) fn paths(options: &Options) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let launcher = immutable(&options.launcher)?;
    let sway_binary = immutable(&options.sway)?;
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
    let output = fs::canonicalize(&options.output)?;
    Ok((launcher, sway_binary, output))
}

pub(super) fn variables(
    launcher: &std::path::Path,
    private: &PrivateRoot,
) -> Result<BTreeMap<String, String>> {
    let mut values = launcher_environment(launcher)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
    ] {
        let directory = private.0.join(key.to_lowercase());
        fs::create_dir(&directory)?;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
        values.insert(key.into(), directory.display().to_string());
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    for (key, value) in [
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_IM_MODULE", ""),
        ("NO_AT_BRIDGE", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.into(), value.into());
    }
    Ok(values)
}

pub(super) fn renderer(options: &Options, values: &mut BTreeMap<String, String>) -> Result<()> {
    if options.corner_preview && !options.hardware_preview {
        for (key, value) in [
            ("WLR_RENDERER", "gles2"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe"),
        ] {
            values.insert(key.into(), value.into());
        }
        values.remove("LIBGL_ALWAYS_SOFTWARE");
        let mesa = Path::new(env!("LUMEN_TEST_MESA"));
        values.insert(
            "LIBGL_DRIVERS_PATH".into(),
            mesa.join("lib/dri").display().to_string(),
        );
        values.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            mesa.join("share/glvnd/egl_vendor.d/50_mesa.json")
                .display()
                .to_string(),
        );
    }
    if options.hardware_preview {
        require(
            options.corner_preview,
            "Hardware preview requires a corner capture",
        )?;
        values.insert("WLR_RENDERER".into(), "gles2".into());
        for key in [
            "WLR_RENDERER_FORCE_SOFTWARE",
            "LIBGL_ALWAYS_SOFTWARE",
            "LIBGL_DRIVERS_PATH",
            "__EGL_VENDOR_LIBRARY_FILENAMES",
            "MESA_LOADER_DRIVER_OVERRIDE",
        ] {
            values.remove(key);
        }
    }
    Ok(())
}
