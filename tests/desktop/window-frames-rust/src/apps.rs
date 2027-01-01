use super::*;

pub(super) fn gtk(f: &mut Fixture) -> Result<()> {
    f.call(
        "gsettings",
        &[
            "set",
            "org.gnome.desktop.wm.preferences",
            "button-layout",
            ":",
        ],
    )?;
    f.launch("evince", &["--new-window"], "gtk.log", false)?;
    wait("GTK application", || {
        Ok(f.leaves()?
            .iter()
            .any(|n| n["app_id"] == "org.gnome.Evince")
            .then_some(()))
    })?;
    f.grim("gtk-frame.png")?;
    fs::write(
        f.out.join("gtk-tree.json"),
        serde_json::to_string_pretty(&f.leaves()?)?,
    )?;
    println!("PASS: GTK header-bar application loads under the common frame.");
    f.ipc("[app_id=\"org.gnome.Evince\"] kill")?;
    wait("GTK close", || Ok(f.leaves()?.is_empty().then_some(())))?;
    Ok(())
}

pub(super) fn qt(f: &mut Fixture) -> Result<()> {
    let qt = f.out.join("qt.qml");
    fs::write(
        &qt,
        "import QtQuick\nimport Quickshell\nimport Quickshell.Wayland\nShellRoot { PanelWindow { anchors \
            {top:true;bottom:true;left:true;right:true} exclusionMode:ExclusionMode.Ignore; \
            WlrLayershell.layer:WlrLayer.Background;color:\"#808080\" } FloatingWindow { title:\"Qt Frame Test\"; \
            visible:true; implicitWidth:600; implicitHeight:400; Rectangle {anchors.fill:parent;color:\"#f2f2f4\"} } }",
    )?;
    use std::fs::OpenOptions;
    OpenOptions::new().append(true).open(f.out.join("test.conf"))?
        .write_all(b"for_window [title=\"^Qt Frame Test$\"] floating enable, resize set width 600 px height 400 \
        px, move position center\n")?;
    f.ipc("reload")?;
    f.launch("quickshell", &["-p", &s(&qt)], "qt.log", false)?;
    f.wait_named("Qt Frame Test")?;
    nap(400);
    f.grim("qt-frame.png")?;
    Ok(())
}

pub(super) fn effects(f: &mut Fixture) -> Result<()> {
    if f.effects {
        let node = f.named("Qt Frame Test")?;
        let rect = &node["rect"];
        let x = number(rect, "x")?;
        let y = number(rect, "y")? - number(&node["deco_rect"], "height")?;
        let image = RgbImage::read(&f.out.join("qt-frame.png"))?;
        let corner = image.pixel(x, y)[0] as f64 / 255.0;
        let shadow = image.pixel(x - 6, number(rect, "y")? + 100)[0] as f64 / 255.0;
        ensure(
            (corner - 128.0 / 255.0).abs() < 0.04,
            format!("Rounded corner failed: {corner} {node}"),
        )?;
        ensure(
            shadow > 0.1 && shadow < 0.49,
            format!("Shadow failed: {shadow} {node}"),
        )?;
        println!("PASS: rounded corner reveals the background and floating shadow darkens it.");
    }
    f.ipc("[title=\"^Qt Frame Test$\"] kill")?;
    wait("Qt close", || Ok(f.leaves()?.is_empty().then_some(())))?;
    Ok(())
}

pub(super) fn utility(f: &mut Fixture) -> Result<Value> {
    let utility = f.out.join("utility.qml");
    fs::write(
        &utility,
        "import QtQuick\nimport Quickshell\nShellRoot { FloatingWindow {title:\"Window Overview\";visible:true;\
            implicitWidth:400;implicitHeight:300;Rectangle{anchors.fill:parent;color:\"#f2f2f4\"}}}",
    )?;
    f.launch("quickshell", &["-p", &s(&utility)], "utility.log", false)?;
    f.wait_named("Window Overview")?;
    let before = wait("utility placement", || {
        Ok(f.leaves()?.into_iter().find(|n| {
            n["name"] == "Window Overview"
                && n["rect"]["width"] == 1280
                && n["rect"]["height"] == 868
        }))
    })?;
    Ok(before)
}

pub(super) fn unmanaged(f: &mut Fixture, before: &Value) -> Result<()> {
    f.ipc("[title=\"^Window Overview$\"] lumen_window minimize")?;
    f.ipc("[title=\"^Window Overview$\"] lumen_window fill")?;
    let after = f.named("Window Overview")?;
    ensure(
        after["scratchpad_state"] == "none"
            && after["rect"] == before["rect"]
            && after["fullscreen_mode"] == 0,
        format!("Utility accepted unsupported action: {after}"),
    )?;
    f.ipc("[title=\"^Window Overview$\"] lumen_window close")?;
    wait("utility close", || Ok(f.leaves()?.is_empty().then_some(())))?;
    println!("PASS: utility windows reject unsupported minimize/fill actions.");
    Ok(())
}

pub(super) fn electron(f: &mut Fixture) -> Result<()> {
    let home = f.out.join("test-home");
    fs::create_dir_all(&home)?;
    f.env.insert("HOME".into(), s(&home));
    let obsidian = PathBuf::from(&f.env["XDG_CONFIG_HOME"]).join("obsidian/obsidian.json");
    fs::create_dir_all(obsidian.parent().ok_or("Obsidian config has no parent")?)?;
    fs::write(&obsidian, "{\"frame\":\"native\",\"updateDisabled\":true}")?;
    f.launch(
        "obsidian",
        &["--ozone-platform=wayland", "--disable-gpu"],
        "electron.log",
        false,
    )?;
    let leaves = wait("Electron application", || {
        Ok((!f.leaves()?.is_empty()).then_some(f.leaves()?))
    })?;
    f.grim("electron-frame.png")?;
    fs::write(
        f.out.join("electron-tree.json"),
        serde_json::to_string_pretty(&leaves)?,
    )?;
    f.buttons("electron-frame.png", &leaves[0], 1)?;
    println!(
        "PASS: Qt and Electron native-frame applications load; all three traffic lights render."
    );
    Ok(())
}
