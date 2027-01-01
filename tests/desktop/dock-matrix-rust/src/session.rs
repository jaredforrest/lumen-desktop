use super::*;

pub(super) fn environment(root: &Path) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for key in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for key in ["CONFIG", "CACHE", "STATE", "DATA"] {
        values.insert(
            format!("XDG_{key}_HOME"),
            root.join(key.to_lowercase()).display().to_string(),
        );
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", ""),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        values.insert(key.into(), value.into());
    }
    values
}
pub(super) fn outer(options: &Options) -> Result<()> {
    require(!options.output.exists(), "Fresh output directory required")?;
    let assets = fs::canonicalize(&options.assets)?;
    require(assets.is_dir(), "Existing shell assets required")?;
    fs::create_dir_all(&options.output)?;
    let output = fs::canonicalize(&options.output)?;
    let mut launch = Command::new(program("timeout")?);
    launch
        .arg("90s")
        .arg(program("dbus-run-session")?)
        .arg("--")
        .arg(env::current_exe()?);
    launch
        .arg("--inside")
        .arg("--sway")
        .arg(fs::canonicalize(&options.sway)?)
        .arg("--pointer")
        .arg(fs::canonicalize(&options.pointer)?);
    launch
        .arg("--assets")
        .arg(assets)
        .arg("--output")
        .arg(output);
    let status = launch.status()?;
    require(
        status.success(),
        format!("Private Dock matrix exited {status}"),
    )
}
