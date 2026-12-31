use super::*;

pub(super) fn prepare(options: &Options) -> Result<(PathBuf, BTreeMap<String, String>)> {
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let mut base = env::vars().collect::<BTreeMap<_, _>>();
    let printed = Command::new(options.launcher.as_ref().unwrap())
        .arg("--print-env0")
        .output()?;
    require(printed.status.success(), "Tool environment unavailable")?;
    base.insert(
        "PATH".into(),
        parse_env0(&printed.stdout)
            .remove("PATH")
            .ok_or("Tool PATH unavailable")?,
    );
    for key in [
        "QT_QPA_PLATFORMTHEME",
        "QT_STYLE_OVERRIDE",
        "QT_PLUGIN_PATH",
        "QML_IMPORT_PATH",
        "FONTCONFIG_FILE",
        "FONTCONFIG_PATH",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
        "NO_AT_BRIDGE",
        "GTK_A11Y",
    ] {
        base.remove(key);
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
        ("LUMEN_AUTH_USER", "test-user"),
        ("LUMEN_AUTH_NAME", "Test User"),
        ("LUMEN_AUTH_SESSION", "/bin/true"),
        ("LUMEN_AUTH_STARTUP_TIMING", "1"),
        ("LUMEN_SWAY_STARTUP_TIMING", "1"),
    ] {
        base.insert(key.into(), value.into());
    }
    if !options.system_sway_fonts {
        base.insert(
            "FONTCONFIG_FILE".into(),
            path(options.font_config.as_ref().unwrap()),
        );
    }
    base.insert("GREETD_SOCK".into(), path(&runtime.join("greetd.sock")));
    Ok((runtime, base))
}

pub(super) fn private_environment(
    out: &Path,
    runtime: PathBuf,
    base: BTreeMap<String, String>,
) -> Result<(Fixture, thread::JoinHandle<Result<()>>)> {
    let listener = UnixListener::bind(runtime.join("greetd.sock"))?;
    let requests = Arc::new(Mutex::new(Vec::<Value>::new()));
    let server = thread::spawn(move || serve_greetd(listener, requests));
    let f = Fixture {
        out: out.to_owned(),
        runtime,
        env: base,
        children: Vec::new(),
    };
    Ok((f, server))
}

pub(super) fn config(options: &Options, out: &Path, client: &PathBuf) -> Result<PathBuf> {
    let qml = options.assets.as_ref().unwrap().join("greeter.qml");
    require(qml.is_file(), "Packaged greeter entry missing")?;
    let conf = out.join("sway.conf");
    fs::write(
        &conf,
        format!(
            "output HEADLESS-1 resolution 1920x1080\nxwayland disable\ninput * xkb_layout gb\nexec env \
                FONTCONFIG_FILE={} {} --path {} >{} 2>&1\n",
            shell_quote(options.font_config.as_ref().unwrap()),
            shell_quote(client),
            shell_quote(&qml),
            shell_quote(&out.join("greeter.log"))
        ),
    )?;
    Ok(conf)
}
