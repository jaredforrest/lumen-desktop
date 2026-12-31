use super::*;
impl Fixture {
    pub(super) fn new(options: Options) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let runtime = env::temp_dir().join(format!("lclip-{}-{nonce}", std::process::id()));
        fs::create_dir(&runtime)?;
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
        let mut values = launcher(&runtime, &options)?;
        rendering(&mut values, &options)?;
        let assets = options.output.join("assets");
        copy_tree(&options.source.join("res/lumen-desktop"), &assets)?;
        let appearance = options.output.join("appearance.json");
        save(
            &appearance,
            &json!({"font":"Interlude Variable","palette":{"background":"#f2f2f4","surface":"#ffffff","field":"#e5e5e8",
                        "text":"#202023","muted":"#626267","border":"#c8c8ce","hover":"#dedee3","accent":"#007aff",
                        "selectedText":"#000000"},"preferences":{"mode":"light","reduceMotion":true,
                        "reduceTransparency":true}}),
        )?;
        values.insert(
            "LUMEN_APPEARANCE_STATE".into(),
            appearance.display().to_string(),
        );
        let qml = options.output.join("shell.qml");
        fs::write(&qml, include_str!("../fixture.qml"))?;
        let config = options.output.join("sway.conf");
        let mut text = format!(
            "font sans 10\noutput * resolution 1920x1440\noutput HEADLESS-1 position 0 0 scale 1\noutput HEADLESS-2 \
                resolution 1000x700 position 1920 0 scale 1.25\noutput * bg #29445b solid_color\ndefault_border pixel \
                0\ndefault_floating_border pixel 0\nfor_window [all] floating enable\nfor_window [title=\"^System \
                Settings$\"] border {}\n",
            if options.native_frame {
                "normal 1"
            } else {
                "pixel 0"
            }
        );
        if options.effects {
            text.push_str("corner_radius 12\nshadows enable\nanimation_duration_ms 0\n");
        }
        fs::write(config, text)?;
        Ok(Self {
            options,
            env: values,
            runtime,
            qml,
            assets,
            processes: Vec::new(),
            pointer: None,
        })
    }
}
fn launcher(runtime: &Path, options: &Options) -> Result<Environment> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    values.insert("HOME".into(), runtime.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), runtime.display().to_string());
    for (key, dir) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
    ] {
        values.insert(key.into(), runtime.join(dir).display().to_string());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    let raw = Command::new(&options.launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(&values)
        .output()?;
    require(raw.status.success(), "Launcher environment failed")?;
    for row in raw.stdout.split(|byte| *byte == 0) {
        if let Some(index) = row.iter().position(|byte| *byte == b'=') {
            values.insert(
                String::from_utf8(row[..index].to_vec())?,
                String::from_utf8(row[index + 1..].to_vec())?,
            );
        }
    }
    Ok(values)
}
fn rendering(values: &mut Environment, options: &Options) -> Result<()> {
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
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
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "1"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        (
            "LUMEN_UNIFIED_OWNED_HEADERS",
            if options.native_frame { "0" } else { "1" },
        ),
    ] {
        values.insert(key.into(), value.into());
    }
    if options.backend == "opengl" {
        values.remove("QT_QUICK_BACKEND");
        values.insert("QSG_RHI_BACKEND".into(), "opengl".into());
    }
    Ok(())
}
