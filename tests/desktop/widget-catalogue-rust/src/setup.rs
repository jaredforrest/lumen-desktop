use super::shell_assets::copy_tree;
use super::*;
impl Fixture {
    pub(super) fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let mut values = environment(&options)?;
        let assets = options.output.join("assets");
        copy_tree(&options.source.join("res/lumen-desktop"), &assets)?;
        let palette: Value =
            serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
        let appearance = options.output.join("appearance.json");
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette[&options.theme],"preferences":{}}),
        )?;
        values.insert(
            "LUMEN_APPEARANCE_STATE".into(),
            appearance.display().to_string(),
        );
        let qml = options.output.join("shell.qml");
        fs::write(&qml, include_str!("../fixture.qml"))?;
        Ok(Self {
            options,
            env: values,
            runtime,
            qml,
            processes: Vec::new(),
            pointer: None,
        })
    }
}
fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    let mut values = shell_assets::launcher_values(&options.launcher)?;
    let renderer = if options.effects { "gles2" } else { "pixman" };
    let force = if options.effects { "1" } else { "0" };
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", renderer),
        ("WLR_RENDERER_FORCE_SOFTWARE", force),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        values.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    Ok(values)
}
