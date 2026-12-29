use super::*;
impl Fixture {
    pub(super) fn new(options: Options) -> Result<Self> {
        fs::create_dir_all(&options.output)?;
        let private = PathBuf::from(env::var("LUMEN_TEST_PRIVATE_ROOT")?);
        let mut vars = environment(&options, &private)?;
        let assets = appearance(&private, &mut vars)?;
        let connection = Connection::session()?;
        let mut fixture = Self {
            options,
            private,
            vars,
            assets,
            children: Children(Vec::new()),
            connection,
            compositor: 0,
            server: 0,
            qml: PathBuf::new(),
        };
        launch(&mut fixture)?;
        copy_tree(&fixture.assets, &fixture.private.join("assets"))?;
        let scene = match fixture.options.scenario.as_str() {
            "lock" => include_str!("../lock.qml"),
            "recovery" => include_str!("../recovery.qml"),
            "focus-presentation" => include_str!("../focus_presentation.qml"),
            _ => return Err(fail("Unknown notification scenario")),
        };
        fixture.qml = fixture.private.join("fixture.qml");
        fs::write(&fixture.qml, scene)?;
        Ok(fixture)
    }
}
fn environment(options: &Options, private: &Path) -> Result<BTreeMap<String, String>> {
    let mut vars = launcher_env(&options.launcher)?;
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
    ] {
        let value = if key == "XDG_RUNTIME_DIR" {
            private.join("r")
        } else {
            private.join(key)
        };
        fs::create_dir_all(&value)?;
        fs::set_permissions(&value, fs::Permissions::from_mode(0o700))?;
        vars.insert(key.into(), path(&value));
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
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
        ("QT_IM_MODULE", "compose"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_LOCK_PREVIEWS", "0"),
    ] {
        vars.insert(key.into(), value.into());
    }
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}/no-system-bus", private.display()),
    );
    Ok(vars)
}
fn appearance(private: &Path, vars: &mut Environment) -> Result<PathBuf> {
    let assets = PathBuf::from(
        vars.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Missing packaged assets")?,
    );
    require(
        assets.join("shell/NotificationState.qml").is_file(),
        "Packaged notification assets missing",
    )?;
    vars.insert(
        "LUMEN_NOTIFICATION_STATE".into(),
        path(&private.join("history")),
    );
    vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        path(&private.join("settings.json")),
    );
    fs::write(
        private.join("settings.json"),
        r#"{"notifications":{"preview":"when_unlocked","policies":{}}}"#,
    )?;
    let palette = read(&assets.join("appearance/palette.json"))?;
    save(
        &private.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
    )?;
    vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        path(&private.join("appearance.json")),
    );
    Ok(assets)
}
fn launch(fixture: &mut Fixture) -> Result<()> {
    fs::write(
        fixture.private.join("sway.conf"),
        "output HEADLESS-1 resolution 1100x800\nxwayland disable\nseat seat0 fallback true\n",
    )?;
    fixture.vars.insert(
        "SWAYSOCK".into(),
        path(&fixture.private.join("r/compositor.sock")),
    );
    fixture.start_compositor("sway.log")?;
    fixture.server = fixture.start(
        "notifications.log",
        &path(Path::new(
            fixture
                .vars
                .get("LUMEN_NOTIFICATION_HELPER")
                .ok_or("Missing notification helper")?,
        )),
        &["serve"],
        false,
    )?;
    wait("notification server", || {
        Ok((fixture
            .snapshot()
            .ok()
            .and_then(|v| v["lock"]["locked"].as_bool())
            == Some(false))
        .then_some(()))
    })?;
    Ok(())
}
