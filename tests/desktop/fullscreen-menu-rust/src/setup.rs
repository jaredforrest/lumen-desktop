use super::*;

fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for row in fs::read_dir(source)? {
        let row = row?;
        let path = row.path();
        let destination = target.join(row.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination)?;
        } else if path.is_file() {
            fs::copy(path, destination)?;
        }
    }
    Ok(())
}

pub(super) fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    let raw = Command::new(&options.launcher)
        .arg("--print-env0")
        .output()?;
    require(raw.status.success(), "Launcher environment failed")?;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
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

pub(super) fn settings(options: &Options, values: &mut BTreeMap<String, String>) -> Result<()> {
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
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
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        (
            "LUMEN_COMPOSITOR_EFFECTS",
            if options.effects { "1" } else { "0" },
        ),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
    ] {
        values.insert(key.into(), value.into());
    }
    if options.effects {
        values.insert("WLR_RENDERER_FORCE_SOFTWARE".into(), "1".into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(key);
    }
    Ok(())
}

pub(super) fn appearance(
    options: &Options,
    values: &mut BTreeMap<String, String>,
) -> Result<(PathBuf, PathBuf)> {
    let assets = options.output.join("assets");
    copy_tree(&options.source.join("res/lumen-desktop"), &assets)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = options.output.join("appearance.json");
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{},
                "menuBarPreferences":{"fullscreenVisibility":"automatic"}}),
    )?;
    values.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    Ok((assets, appearance))
}

pub(super) fn instrument(
    options: &Options,
    assets: &std::path::Path,
) -> Result<(PathBuf, PathBuf)> {
    let qml = assets.join("shell/shell.qml");
    let original = fs::read_to_string(&qml)?;
    let index = original.rfind('}').ok_or("Shell QML missing root brace")?;
    fs::write(
        &qml,
        format!(
            "{}{}{}",
            &original[..index],
            include_str!("../shell.qml.inc"),
            "}\n"
        ),
    )?;
    let menu_file = assets.join("shell/MenuBar.qml");
    let menu = fs::read_to_string(&menu_file)?;
    fs::write(menu_file, menu.replace("    id: bar", "    id: bar\n    function pointerAudit(){return \
        {hovered:barHover.hovered,brand:brandButton.pointerAudit()};}"))?;
    let button_file = assets.join("shell/MenuButton.qml");
    let button = fs::read_to_string(&button_file)?;
    fs::write(button_file, button.replace("    id: button", "    id: button\n    function pointerAudit(){return \
        {inside:mouse.containsMouse,x:mouse.mouseX,y:mouse.mouseY};}"))?;
    let client = options.output.join("client.qml");
    fs::write(&client, include_str!("../client.qml"))?;
    Ok((qml, client))
}
