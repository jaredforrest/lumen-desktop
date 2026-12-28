use super::*;

pub(super) fn auth_assets(options: &Options, out: &Path) -> Result<PathBuf> {
    let assets = out.join("assets");
    copy_tree(
        options.assets.as_ref().map(|v| v.as_path()).unwrap_or(
            &options
                .source
                .as_ref()
                .unwrap()
                .join("res/lumen-desktop/auth"),
        ),
        &assets.join("auth"),
    )?;
    for entry in WalkDir::new(assets.join("auth")) {
        let entry = entry?;
        fs::set_permissions(
            entry.path(),
            fs::Permissions::from_mode(if entry.file_type().is_dir() {
                0o755
            } else {
                0o644
            }),
        )?;
    }
    // Screenshot comparisons must not fail when login and lock straddle a minute.
    let auth_view = assets.join("auth/AuthView.qml");
    let original = fs::read_to_string(&auth_view)?;
    require(
        original.matches("new Date()").count() == 2,
        "Clock fixture needs review",
    )?;
    fs::write(
        &auth_view,
        original.replace("new Date()", "new Date(2026, 0, 2, 3, 4, 5)"),
    )?;
    fs::create_dir(assets.join("shell"))?;
    let wallpaper = options
        .source
        .as_ref()
        .unwrap()
        .join("res/lumen-desktop/shell/wallpaper.png");
    fs::copy(&wallpaper, assets.join("shell/wallpaper.png"))?;
    fs::copy(&wallpaper, assets.join("auth/wallpaper.png"))?;
    Ok(assets)
}

pub(super) fn environment(options: &Options, out: &Path, runtime: PathBuf) -> Result<Fixture> {
    let mut base = env::vars().collect::<BTreeMap<_, _>>();
    let printed = Command::new(options.launcher.as_ref().unwrap())
        .arg("--print-env0")
        .output()?;
    require(printed.status.success(), "Launcher environment unavailable")?;
    base.extend(parse_env0(&printed.stdout));
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("GDK_BACKEND", "wayland"),
        ("LUMEN_AUTH_SESSION", "/bin/true"),
        ("LUMEN_AUTH_USER", "test-user"),
        ("LUMEN_AUTH_NAME", "Test User"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        base.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        base.remove(key);
    }
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "DBUS_SESSION_BUS_ADDRESS",
        "DBUS_SYSTEM_BUS_ADDRESS",
    ] {
        if let Ok(value) = env::var(key) {
            base.insert(key.into(), value);
        }
    }
    if let Some(value) = &options.font_config {
        base.insert("FONTCONFIG_FILE".into(), path(value));
    }
    let f = Fixture {
        out: out.to_owned(),
        runtime,
        env: base,
        children: Vec::new(),
    };
    Ok(f)
}

pub(super) fn start_sway(options: &Options, out: &Path, f: &mut Fixture) -> Result<()> {
    let conf = out.join("sway.conf");
    fs::write(
        &conf,
        "output HEADLESS-1 resolution 1920x1080\nxwayland disable\ninput * xkb_layout gb\n",
    )?;
    f.launch(
        &[
            &path(options.sway.as_ref().unwrap()),
            "--unsupported-gpu",
            "-c",
            &path(&conf),
        ],
        "sway",
    )?;
    let sway_socket = wait("private compositor", || f.socket("sway-ipc").map(Some))?;
    let display = wait("private display", || {
        Ok(fs::read_dir(&f.runtime)?
            .filter_map(|v| v.ok())
            .map(|v| v.file_name().to_string_lossy().into_owned())
            .find(|v| v.starts_with("wayland-") && !v.ends_with(".lock")))
    })?;
    f.env.insert("SWAYSOCK".into(), path(&sway_socket));
    f.env.insert("WAYLAND_DISPLAY".into(), display);
    Ok(())
}
