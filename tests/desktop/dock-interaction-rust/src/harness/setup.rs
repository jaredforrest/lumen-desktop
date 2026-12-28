use super::*;
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for row in fs::read_dir(source)? {
        let entry = row?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination)?;
        } else if path.is_file() {
            fs::copy(path, destination)?;
        }
    }
    Ok(())
}
impl Fixture {
    pub fn new(options: Options, qml_source: &str) -> Result<Self> {
        fs::create_dir(&options.output)?;
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let values = environment(&options)?;
        let portal = options.output.join("config/xdg-desktop-portal");
        fs::create_dir_all(&portal)?;
        fs::write(portal.join("portals.conf"), "[preferred]\ndefault=none\n")?;
        let assets = options.output.join("assets");
        copy_tree(&options.source.join("res/lumen-desktop/shell"), &assets)?;
        let qml = assets.join("fixture.qml");
        fs::write(&qml, qml_source)?;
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
    let raw = Command::new(&options.launcher)
        .arg("--print-env0")
        .output()?;
    require(raw.status.success(), "Launcher environment failed")?;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for row in raw.stdout.split(|byte| *byte == 0) {
        if let Some(index) = row.iter().position(|byte| *byte == b'=') {
            let key = String::from_utf8(row[..index].to_vec())?;
            values.insert(key, String::from_utf8(row[index + 1..].to_vec())?);
        }
    }
    for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let dir = options.output.join(key.to_lowercase());
        fs::create_dir_all(&dir)?;
        values.insert(format!("XDG_{key}_HOME"), dir.display().to_string());
    }
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("GDK_BACKEND", "wayland"),
        ("GTK_USE_PORTAL", "0"),
        ("GSETTINGS_BACKEND", "memory"),
        ("NO_AT_BRIDGE", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("GTK_A11Y", "none"),
        ("XDG_CURRENT_DESKTOP", "sway"),
    ] {
        values.insert(key.into(), value.into());
    }
    if options.effects {
        for (key, value) in [
            ("WLR_RENDERER", "gles2"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("QT_QUICK_BACKEND", ""),
            ("QSG_RHI_BACKEND", "opengl"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("LUMEN_COMPOSITOR_EFFECTS", "1"),
        ] {
            values.insert(key.into(), value.into());
        }
    }
    for key in [
        "AT_SPI_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
    ] {
        values.remove(key);
    }
    Ok(values)
}
