use super::*;

pub(super) fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    let mut values: BTreeMap<String, String> = env::vars().collect();
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
        ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
    ] {
        values.insert(key.into(), value.into());
    }
    if options.effects {
        values.insert(
            "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
            options
                .egl_vendor
                .as_ref()
                .ok_or("Missing EGL vendor")?
                .display()
                .to_string(),
        );
    }
    Ok(values)
}

pub(super) fn configure(
    options: &Options,
    output: &Path,
    values: &mut BTreeMap<String, String>,
) -> Result<()> {
    let nu = immutable(&program("nu")?)?;
    let source = Path::new("/source/tests/desktop/xwayland-relationships-rust");
    write_nu(
        &output.join("xwayland-server"),
        &nu,
        &fs::read_to_string(source.join("xwayland-wrapper.nu"))?,
    )?;
    write_nu(
        &output.join("display-helper"),
        &nu,
        &fs::read_to_string(source.join("display-helper.nu"))?,
    )?;
    values.insert("WLR_XWAYLAND".into(), "/artifacts/xwayland-server".into());
    values.insert(
        "LUMEN_XWAYLAND_REAL".into(),
        options.xwayland.display().to_string(),
    );
    values.insert(
        "LUMEN_XWAYLAND_NO_XRES".into(),
        if options.without_xres { "1" } else { "0" }.into(),
    );
    fs::write(
        output.join("sway.conf"),
        "output HEADLESS-1 resolution 1280x800\nseat seat0 fallback true\nfocus_follows_mouse no\nxwayland \
            force\nfor_window [all] floating enable\nexec /artifacts/display-helper\n",
    )?;
    Ok(())
}

pub(super) fn launch(
    options: &Options,
    output: &Path,
    values: &BTreeMap<String, String>,
) -> Result<Managed> {
    let sway = Managed::launch(
        &options.sway,
        &["-d", "--unsupported-gpu", "-c", "/artifacts/sway.conf"],
        values,
        &output.join("sway.log"),
    )?;
    Ok(sway)
}

pub(super) fn connect(
    output: &Path,
    runtime: &std::path::Path,
    values: &mut BTreeMap<String, String>,
) -> Result<()> {
    let sock = wait("private compositor", || {
        first_file(runtime, "sway-ipc.", "")
    })?;
    values.insert("SWAYSOCK".into(), sock.display().to_string());
    let wayland = wait("private Wayland socket", || {
        first_file(runtime, "wayland-", ".lock")
    })?;
    values.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("Wayland socket name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    let display = wait("private Xwayland DISPLAY", || {
        let path = output.join("display");
        if path.exists() {
            Ok(Some(fs::read_to_string(path)?))
        } else {
            Ok(None)
        }
    })?;
    require(
        display.starts_with(':'),
        "Private Xwayland display required",
    )?;
    values.insert("DISPLAY".into(), display);
    Ok(())
}

impl Fixture {
    pub(super) fn new(options: &Options) -> Result<Self> {
        let output = Path::new("/artifacts");
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let mut values = setup::environment(options)?;

        setup::configure(options, output, &mut values)?;

        let sway = setup::launch(options, output, &values)?;

        setup::connect(output, &runtime, &mut values)?;

        let keyboard = Keyboard::new(&options.keyboard, &values, &output.join("keyboard.log"))?;
        let first = Client::new("first", &options.client, &values, output)?;
        let second = Client::new("second", &options.client, &values, output)?;
        let mut fixture = Self {
            env: values,
            sway,
            keyboard,
            clients: vec![first, second],
            checks: Vec::new(),
        };
        fixture.map(0, 0)?;
        fixture.map(1, 0)?;
        Ok(fixture)
    }
}
