use super::*;
pub(super) fn inner(opt: &Options) -> Result<()> {
    isolation(opt)?;
    let out = PathBuf::from("/artifacts");
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let mut vars = environment(opt)?;
    let _bus = private_bus(&mut vars, &out, &runtime)?;
    let (template, qml) = assets(&out, &runtime, &mut vars)?;
    let (header_rule, config) = configuration(&out)?;
    let _sway = Managed::launch(
        opt.sway.to_str().ok_or("Compositor path")?,
        &["-d", "--unsupported-gpu", "-c", &path_string(&config)],
        &vars,
        &out.join("sway.log"),
        false,
    )?;
    connect(&runtime, &mut vars)?;
    let (_keyboard, mut pointer) = input(&out, &vars, opt)?;
    let shell = Managed::launch(
        "quickshell",
        &["-p", &path_string(&qml)],
        &vars,
        &out.join("shell.log"),
        false,
    )?;
    let driver = Driver {
        vars,
        out,
        qml,
        shell_pid: shell.0.id(),
    };
    checks::verify(&driver, &mut pointer, opt, template, &header_rule)
}
fn isolation(opt: &Options) -> Result<()> {
    // SAFETY: getuid has no preconditions and reports the real user ID.
    ensure(unsafe { libc::getuid() } != 0, "Fixture ran as root")?;
    ensure(
        path_string(&fs::read_link("/proc/self/ns/net")?) != opt.parent_net,
        "Host network namespace visible",
    )?;
    for name in ["dri", "snd", "video0"] {
        ensure(!Path::new("/dev").join(name).exists(), "Host device visible")?;
    }
    ensure(
        Path::new("/dev/udmabuf").exists() == opt.effects,
        "Unexpected udmabuf mapping",
    )?;
    Ok(())
}
fn environment(opt: &Options) -> Result<Environment> {
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    for (key, value) in launcher_env(&opt.launcher)? {
        vars.insert(key, value);
    }
    for (key, value) in [
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
    ] {
        vars.insert(key.into(), value.into());
    }
    if opt.effects {
        vars.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            path_string(opt.egl.as_ref().ok_or("Mesa vendor missing")?),
        );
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
fn assets(out: &Path, runtime: &Path, vars: &mut Environment) -> Result<(&'static Path, PathBuf)> {
    let assets = out.join("assets");
    let installed = vars
        .get("LUMEN_DESKTOP_ASSETS")
        .ok_or("Installed assets missing")?;
    copy_tree(Path::new(installed), &assets)?;
    for name in [
        "SettingsNotifications.qml",
        "SettingsWindowGroups.qml",
        "SettingsWindowControls.qml",
        "SettingsWindow.qml",
        "SettingsAppearance.qml",
        "SettingsDesktop.qml",
        "SettingsSearchPane.qml",
        "SettingsContent.qml",
        "SettingsNavigation.qml",
        "SettingsSearch.js",
        "DesktopSearchControls.js",
        "PreferenceSearchControls.js",
    ] {
        ensure(
            fs::read(assets.join("shell").join(name))?
                == fs::read(Path::new("/source/res/lumen-desktop/shell").join(name))?,
            format!("Installed source mismatch: {name}"),
        )?;
    }
    let template = Path::new("/source/tests/desktop/fixtures/settings_search_window.qml");
    let qml = out.join("shell.qml");
    fs::copy(template, &qml)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = runtime.join("appearance.json");
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"reduceMotion":true}}),
    )?;
    vars.insert("LUMEN_APPEARANCE_STATE".into(), path_string(&appearance));
    Ok((template, qml))
}
fn configuration(out: &Path) -> Result<(String, PathBuf)> {
    let header_rule = fs::read_to_string("/source/res/lumen-desktop/sway.conf")?
        .lines()
        .find(|line| {
            line.starts_with("for_window [app_id=")
                && line.contains("System Settings")
                && line.ends_with("border pixel 0")
        })
        .ok_or("Production settings header rule missing")?
        .to_owned();
    let config = out.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1280x900\nseat seat0 fallback true\nfocus_follows_mouse no\nfor_window [all] \
                floating enable\n{header_rule}\n"
        ),
    )?;
    Ok((header_rule, config))
}
fn connect(runtime: &Path, vars: &mut Environment) -> Result<()> {
    vars.insert(
        "SWAYSOCK".into(),
        path_string(&wait("private compositor", || {
            first(runtime, "sway-ipc.", ".lock")
        })?),
    );
    vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("private display", || {
            Ok(first(runtime, "wayland-", ".lock")?
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned()))
        })?,
    );
    let version: Value =
        serde_json::from_str(&run_command("swaymsg", &["-r", "-t", "get_version"], vars)?)?;
    for (key, capability) in [
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "native_window_controls"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "native_window_actions"),
        ("LUMEN_COMPOSITOR_EFFECTS", "compositor_effects"),
    ] {
        vars.insert(
            key.into(),
            if version[capability] == true {
                "1"
            } else {
                "0"
            }
            .into(),
        );
    }
    Ok(())
}
fn input(out: &Path, vars: &Environment, opt: &Options) -> Result<(Managed, Managed)> {
    let _keyboard = Managed::launch(
        "wtype",
        &["-s", "60000"],
        vars,
        &out.join("keyboard.log"),
        false,
    )?;
    let mut pointer = Managed::launch(
        opt.pointer.to_str().ok_or("Pointer path")?,
        &["pointer", "move", "0", "0"],
        vars,
        &out.join("pointer.log"),
        true,
    )?;
    pointer.write("m 0 0\n")?;
    Ok((_keyboard, pointer))
}
