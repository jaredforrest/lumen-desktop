use super::*;

pub(super) fn source(o: &Opt, f: &mut Session) -> Result<(PathBuf, Vec<u8>)> {
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "1"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
        ("NO_AT_BRIDGE", "0"),
        ("GTK_A11Y", "atspi"),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if o.effects { "1" } else { "0" },
        ),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
    ]);
    let source = f.root.path().join("original.png");
    Raster {
        width: 160,
        height: 100,
        pixels: [255, 255, 255].repeat(160 * 100),
    }
    .save(&source)?;
    let original = fs::read(&source)?;
    Ok((source, original))
}

pub(super) fn instrument(f: &mut Session) -> Result<PathBuf> {
    let assets = f.out.join("assets");
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("installed assets")?,
    );
    copy_tree(&installed, &assets)?;
    let quick = assets.join("shell/QuickLookWindow.qml");
    let (quick_original, quick_modified) = patch(
        &quick,
        "    id:root\n",
        "    id:root\n    readonly property var fixtureMenu:previewActions\n    readonly property var \
            fixtureMarkup:markup\n",
    )?;
    let markup = assets.join("shell/ImageMarkupDialog.qml");
    let (markup_original, _) = patch(
        &markup,
        "    id:root\n",
        "    id:root\n    readonly property var fixtureImage:image\n",
    )?;
    let _ = patch(
        &markup,
        "function saveTo(value,intent){",
        "function saveTo(value,intent){console.log(\"MARKUP_SELECTED_DESTINATION \"+value);",
    )?;
    let markup_modified = sha_file(&markup)?;
    fs::write(
        f.out.join("instrumentation.json"),
        serde_json::to_vec_pretty(
            &json!({"quickOriginalSha256":quick_original,"quickModifiedSha256":quick_modified,
                    "markupOriginalSha256":markup_original,"markupModifiedSha256":markup_modified,
                    "scope":
                        "Read-only actual Quick Look menu, markup and Image access; no action implementation changed"}),
        )?,
    )?;
    Ok(assets)
}

pub(super) fn appearance(f: &mut Session, assets: &std::path::Path) -> Result<PathBuf> {
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = f.root.path().join("appearance.json");
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
        )?,
    )?;
    f.set("LUMEN_APPEARANCE_STATE", s(&appearance));
    let qml = f.out.join("shell.qml");
    fs::write(&qml, include_str!("../../../markup.qml"))?;
    Ok(qml)
}

pub(super) fn launch(
    o: &Opt,
    f: &mut Session,
    qml: &std::path::Path,
) -> Result<(usize, PhysicalKeyboard, u32)> {
    f.start_bus()?;
    let config = f.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1200x900\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse \
            no\nfor_window [all] floating enable\n",
    )?;
    f.launch(
        &s(&o.sway),
        &["--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    let pointer = f.launch(
        &s(&o.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    let keyboard = PhysicalKeyboard::start(&o.keyboard, &f.env, &f.out.join("keyboard.log"))?;
    let shell = f.launch("quickshell", &["-p", &s(qml)], "shell.log", false)?;
    let shell = f.child_pid(shell);
    Ok((pointer, keyboard, shell))
}
