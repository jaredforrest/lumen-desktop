use super::*;
impl Fixture {
    pub fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let vars = environment(&options)?;
        let source = PathBuf::from(
            vars.get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Packaged assets missing")?,
        );
        let assets = options.output.join("assets");
        copy_tree(&source, &assets)?;
        let shell = assets.join("shell");
        let mut fixture = Self {
            options,
            vars,
            runtime,
            shell,
            session: Connection::session()?,
            a11y: Connection::session()?,
            processes: Vec::new(),
            pointer: 0,
        };
        prepare(&mut fixture, &assets)?;
        accessibility(&mut fixture)?;
        compositor(&mut fixture)?;
        fixture.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log", false)?;
        let pointer = fixture.options.pointer_tool.clone();
        fixture.pointer = fixture.launch(
            &pointer,
            &["pointer", "move", "0", "0"],
            "pointer.log",
            true,
        )?;
        fixture.launch(
            Path::new("quickshell"),
            &["-p", &fixture.shell.display().to_string()],
            "shell.log",
            false,
        )?;
        wait_true("owned MenuBar", || Ok(fixture.state()?["ready"] == true))?;
        Ok(fixture)
    }
}
fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    let mut vars = launcher_environment(&options.launcher)?;
    for (key, value) in [
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
        ("GSETTINGS_BACKEND", "memory"),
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
        (
            "LIBGL_ALWAYS_SOFTWARE",
            if options.effects { "0" } else { "1" },
        ),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("GLOBAL_MENU_ENABLED", "1"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "NO_AT_BRIDGE",
        "GTK_A11Y",
        "AT_SPI_BUS_ADDRESS",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
fn prepare(fixture: &mut Fixture, assets: &Path) -> Result<()> {
    fixture.call(
        "lumen-fixture-providers",
        &[
            "isolate",
            &fixture.shell.display().to_string(),
            &fixture.options.output.display().to_string(),
        ],
    )?;
    fixture.instrument()?;
    let palette = read(&assets.join("appearance/palette.json"))?;
    let appearance = PathBuf::from(
        fixture
            .vars
            .get("XDG_STATE_HOME")
            .ok_or("State directory missing")?,
    )
    .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent missing")?)?;
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],
                "preferences":if fixture.options.scenario == "keyboard" { json!({"textScale":1.5,"reduceMotion":true}) }
                else { json!({}) }}),
    )?;
    Ok(())
}
fn accessibility(fixture: &mut Fixture) -> Result<()> {
    let atspi = fixture.options.atspi.clone();
    fixture.launch(
        &atspi.join("libexec/at-spi-bus-launcher"),
        &["--launch-immediately"],
        "bus.log",
        false,
    )?;
    wait_true("private accessibility bus", || {
        name_owned(&fixture.session, "org.a11y.Bus")
    })?;
    let status = Proxy::new(
        &fixture.session,
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Status",
    )?;
    status.set_property("IsEnabled", true)?;
    let service = Proxy::new(
        &fixture.session,
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Bus",
    )?;
    let address: String = service.call("GetAddress", &())?;
    require(
        address.starts_with(&format!("unix:path={}/", fixture.runtime.display())),
        "Accessibility bus escaped private runtime",
    )?;
    fixture
        .vars
        .insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
    fixture.a11y = zbus::blocking::connection::Builder::address(address.as_str())?.build()?;
    fixture.launch(
        &atspi.join("libexec/at-spi2-registryd"),
        &[],
        "registry.log",
        false,
    )?;
    wait_true("private AT-SPI registry", || {
        name_owned(&fixture.a11y, "org.a11y.atspi.Registry")
    })?;
    Ok(())
}
fn compositor(fixture: &mut Fixture) -> Result<()> {
    let config = fixture.options.output.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1280x1000\nseat seat0 fallback true\nxwayland {}\nfocus_follows_mouse \
                no\nfor_window [all] floating enable\n",
            if fixture.options.scenario == "keyboard" {
                "enable"
            } else {
                "disable"
            }
        ),
    )?;
    let sway = fixture.options.sway.clone();
    fixture.launch(
        &sway,
        &["--unsupported-gpu", "-c", &config.display().to_string()],
        "sway.log",
        false,
    )?;
    let socket = wait("private compositor", || {
        first_file(&fixture.runtime, "sway-ipc", ".lock")
    })?;
    let display = wait("private display", || {
        first_file(&fixture.runtime, "wayland-", ".lock")
    })?;
    fixture
        .vars
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.vars.insert(
        "WAYLAND_DISPLAY".into(),
        display.file_name().unwrap().to_string_lossy().into_owned(),
    );
    Ok(())
}
