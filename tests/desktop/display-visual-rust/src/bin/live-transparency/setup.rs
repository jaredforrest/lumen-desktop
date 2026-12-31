use super::*;
pub(super) fn configure(
    f: &mut Session,
    opt: &Options,
) -> Result<(PathBuf, Value, PathBuf, PathBuf)> {
    f.set_many(&[
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        (
            "LUMEN_COMPOSITOR_EFFECTS",
            if opt.effects { "1" } else { "0" },
        ),
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
    ]);
    let assets = f.root.path().join("assets");
    copy_tree(&opt.source, &assets)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = f.root.path().join("appearance.json");
    f.set("LUMEN_APPEARANCE_STATE", s(&appearance));
    theme(&appearance, &palette, "dark", false)?;
    let qml = f.root.path().join("fixture.qml");
    fs::write(&qml, include_str!("../../../transparency.qml"))?;
    Ok((assets, palette, appearance, qml))
}
pub(super) fn compositor(f: &mut Session, opt: &Options) -> Result<Value> {
    f.start_bus()?;
    let config = f.root.path().join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1600x1000\nseat seat0 fallback true\nfocus_follows_mouse no\nxwayland \
            disable\nfor_window [all] floating enable, border pixel 0, move position 40 60\n",
    )?;
    f.launch(
        &s(&opt.sway),
        &["--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    let output_rect = f
        .outputs()?
        .into_iter()
        .find(|v| v["name"] == "HEADLESS-1")
        .ok_or("HEADLESS-1 missing")?["rect"]
        .clone();
    Ok(output_rect)
}
pub(super) fn input(f: &mut Session, opt: &Options, qml: &Path) -> Result<usize> {
    f.launch("wtype", &["-s", "120000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(&opt.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    f.launch("quickshell", &["-p", &s(&qml)], "shell.log", false)?;
    wait("transparency IPC", 12, || {
        Ok((!ipc(&f, &qml, "state", &[])?.is_empty()).then_some(()))
    })?;
    Ok(pointer)
}
