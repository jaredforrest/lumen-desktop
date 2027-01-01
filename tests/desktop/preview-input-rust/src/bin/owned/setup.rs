use super::*;

pub(super) fn environment(o: &Opt, f: &mut Session) -> Result<()> {
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if o.effects { "1" } else { "0" },
        ),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ]);
    f.start_bus()?;
    Ok(())
}

pub(super) fn instrument(o: &Opt, f: &mut Session) -> Result<(PathBuf, PathBuf)> {
    let out = f.out.clone();
    let assets = out.join("assets");
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Installed assets missing")?,
    );
    copy_tree(&installed, &assets)?;
    let (original, modified) = patch_preview(&assets.join("shell/FilePreview.qml"))?;
    let state = assets.join("shell/OwnedPreviewState.qml");
    let (state_original, state_modified) = if state.exists() {
        let old = fs::read_to_string(&state)?;
        let new = old
            .replace("    objectName:\"owned-preview-state\"","    objectName:\"owned-preview-state\"\n    \
            property var fixtureAccepted:[]")
            .replace("root.result=data;root.received(data);","root.fixtureAccepted=root.fixtureAccepted.concat([{\
            id:data.id,path:data.sourcePath,token:data.sourceToken,duration:data.duration}]);root.result=data;\
            root.received(data);");
        ensure(new != old, "Owned state probe markers changed")?;
        fs::set_permissions(&state, fs::Permissions::from_mode(0o600))?;
        fs::write(&state, &new)?;
        (Some(old), Some(new))
    } else {
        (None, None)
    };
    fs::write(
        out.join("instrumentation.json"),
        serde_json::to_vec_pretty(
            &json!({"launcher":s(&o.launcher),"originalSha256":sha_bytes(original.as_bytes()),
                "modifiedSha256":sha_bytes(modified.as_bytes()),
                "stateOriginalSha256":state_original.as_ref().map(|v|sha_bytes(v.as_bytes())),
                "stateModifiedSha256":state_modified.as_ref().map(|v|sha_bytes(v.as_bytes())),"roundtrip":true,
                "scope":"Hash-verified reversible actual Image/MediaPlayer activation and source-retirement \
                gates; read-only status/accepted reply log. Provider, request, result and URI unchanged."}),
        )?,
    )?;
    Ok((out, assets))
}

pub(super) fn appearance(f: &mut Session, assets: &std::path::Path) -> Result<()> {
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = PathBuf::from(f.env.get("XDG_STATE_HOME").ok_or("State home")?)
        .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
        )?,
    )?;
    Ok(())
}

pub(super) fn documents(f: &mut Session, out: &std::path::Path) -> Result<(PathBuf, PathBuf)> {
    let docs = f.root.path().join("Synthetic");
    fs::create_dir(&docs)?;
    image(&docs.join("image.png"), 320, 240, [255, 0, 0])?;
    image(&docs.join("replacement.png"), 320, 240, [0, 0, 255])?;
    video(f, &docs.join("video.mkv"), "red", 2)?;
    video(f, &docs.join("replacement.mkv"), "blue", 6)?;
    let qml = out.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../../../owned.qml")
            .replace("__DOCS_JSON__", &serde_json::to_string(&s(&docs))?),
    )?;
    Ok((docs, qml))
}

pub(super) fn launch(
    o: &Opt,
    f: &mut Session,
    out: &std::path::Path,
    qml: &std::path::Path,
) -> Result<u32> {
    let conf = out.join("sway.conf");
    fs::write(
        &conf,
        "output HEADLESS-1 resolution 1280x1000\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse \
            no\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    f.launch(
        &s(&o.sway),
        &["--unsupported-gpu", "-c", &s(&conf)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    let shell = f.launch("quickshell", &["-p", &s(qml)], "shell.log", false)?;
    let shell_pid = f.child_pid(shell);
    Ok(shell_pid)
}
