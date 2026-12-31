use super::*;
pub(super) fn prepare(
    f: &mut Session,
    opt: &Options,
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    f.set_many(&[
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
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
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
    ]);
    let repo = fs::canonicalize(&opt.source)?
        .parent()
        .ok_or("Source has no repo root")?
        .parent()
        .ok_or("Source has no repo root")?
        .to_owned();
    let assets = f.out.join("assets");
    copy_tree(&opt.source, &assets)?;
    let appearance = f.out.join("appearance.json");
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":"Interlude Variable","palette":{"background":"#f2f2f4","surface":"#ffffff","field":"#e5e5e8",
                        "text":"#202023","muted":"#626267","border":"#c8c8ce","hover":"#dedee3","accent":"#007aff",
                        "selectedText":"#000000"},"preferences":{"mode":"light","reduceMotion":true,
                        "reduceTransparency":true}}),
        )?,
    )?;
    f.set("LUMEN_APPEARANCE_STATE", s(&appearance));
    let qml = f.out.join("shell.qml");
    fs::write(&qml, include_str!("../../../mixed.qml"))?;
    let mut config = String::from(
        "font sans 10\noutput * resolution 1600x1200\noutput HEADLESS-1 position 0 0 scale 1\noutput HEADLESS-2 \
            position 1600 0 scale 1.25\noutput * bg #29445b solid_color\ndefault_border pixel \
            0\ndefault_floating_border pixel 0\nfor_window [all] floating enable\nfor_window [title=\"^Scale \
            specimen$\"] border normal 1\n",
    );
    if opt.effects {
        config.push_str("corner_radius 12\nshadows enable\nanimation_duration_ms 0\n");
    }
    let config_path = f.out.join("sway.conf");
    fs::write(&config_path, config)?;
    Ok((repo, assets, qml, config_path))
}
pub(super) fn launch(
    f: &mut Session,
    opt: &Options,
    config_path: &Path,
    qml: &Path,
) -> Result<usize> {
    f.start_bus()?;
    f.launch(
        &s(&opt.sway),
        &["-d", "--unsupported-gpu", "-c", &s(&config_path)],
        "compositor.log",
        false,
    )?;
    f.wait_sway(2)?;
    f.ipc("lumen_window margins disable")?;
    f.launch("quickshell", &["-p", &s(&qml)], "shell.log", false)?;
    wait("scale IPC", 15, || {
        Ok((!state(&f, &qml)?.is_null()).then_some(()))
    })?;
    pointer(f, opt)
}
fn pointer(f: &mut Session, opt: &Options) -> Result<usize> {
    let pointer = f.launch(
        &s(&opt.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    f.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    f.write(pointer, "m 0 0\n")?;
    Ok(pointer)
}
