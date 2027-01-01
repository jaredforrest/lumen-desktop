use super::*;

pub(super) fn observers(o: &Opt, f: &mut Session) -> Result<(PathBuf, PathBuf, PathBuf)> {
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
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
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
    ]);
    let out = f.out.clone();
    f.set("PREVIEW_ACTION_AUDIT", s(&out));
    let bin = f.root.path().join("bin");
    fs::create_dir(&bin)?;
    let exe = env::current_exe()?;
    let open = bin.join("xdg-open");
    symlink(&exe, &open)?;
    let context = bin.join("private-context-observer");
    symlink(&exe, &context)?;
    f.set(
        "PATH",
        format!(
            "{}:{}",
            bin.display(),
            f.env.get("PATH").cloned().unwrap_or_default()
        ),
    );
    Ok((out, open, context))
}

pub(super) fn documents(
    f: &mut Session,
    open: &std::path::Path,
) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let docs = f.root.path().join("Documents");
    fs::create_dir(&docs)?;
    let one = docs.join("one.png");
    let two = docs.join("two.png");
    image(&one, [255, 0, 0])?;
    image(&two, [0, 0, 255])?;
    let appdir = f.root.path().join("data/applications");
    fs::create_dir_all(&appdir)?;
    fs::write(
        appdir.join("lumen-private-observer.desktop"),
        format!(
            "[Desktop Entry]\nType=Application\nName=Private Preview Observer\nExec={} \
                %U\nMimeType=image/png;application/octet-stream;\n",
            open.display()
        ),
    )?;
    fs::write(
        appdir.join("mimeinfo.cache"),
        "[MIME Cache]\nimage/png=lumen-private-observer.desktop;\napplication/\
            octet-stream=lumen-private-observer.desktop;\n",
    )?;
    Ok((docs, one, two))
}

pub(super) fn instrument(
    f: &mut Session,
    out: &std::path::Path,
    context: &std::path::Path,
) -> Result<()> {
    let assets = out.join("assets");
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Installed assets missing")?,
    );
    copy_tree(&installed, &assets)?;
    let original = f
        .env
        .get("LUMEN_CONTEXT_TOOLS")
        .cloned()
        .ok_or("Context helper missing")?;
    f.set("LUMEN_CONTEXT_TOOLS", s(context));
    let quick = assets.join("shell/QuickLookWindow.qml");
    let original_qml = fs::read_to_string(&quick)?;
    let marker = "    id:root\n";
    ensure(
        original_qml.matches(marker).count() == 1,
        "QuickLook root marker changed",
    )?;
    let added = "    id:root\n    readonly property var fixtureMenu:previewActions\n";
    let modified = original_qml.replacen(marker, added, 1);
    ensure(
        modified.replacen(added, marker, 1) == original_qml,
        "QuickLook probe roundtrip",
    )?;
    fs::set_permissions(&quick, fs::Permissions::from_mode(0o600))?;
    fs::write(&quick, &modified)?;
    fs::write(
        out.join("instrumentation.json"),
        serde_json::to_vec_pretty(
            &json!({"originalHelper":original,"observer":s(context),"scope":"Fixed OCR and extraction subprocess \
                replaced by a private byte-reading Rust observer; UI, broker, source authority and child \
                supervisor unchanged.","quickOriginalSha256":sha_bytes(original_qml.as_bytes()),
                "quickModifiedSha256":sha_bytes(modified.as_bytes()),"quickScope":"Only read-only actual Menu \
                object exposure for native popup item geometry/status"}),
        )?,
    )?;
    Ok(())
}

pub(super) fn write_shell(out: &std::path::Path, docs: &std::path::Path) -> Result<PathBuf> {
    let qml = out.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../../../actions.qml")
            .replace("__DOCS_JSON__", &serde_json::to_string(&s(docs))?),
    )?;
    Ok(qml)
}

pub(super) fn launch(
    o: &Opt,
    f: &mut Session,
    out: &std::path::Path,
    qml: &std::path::Path,
) -> Result<(usize, u32)> {
    f.start_bus()?;
    let config = out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
            no\ndefault_border none\nfor_window [app_id=\"org.quickshell\"] floating enable, move position 20 20\n",
    )?;
    f.launch(
        &s(&o.sway),
        &["--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "600000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(&o.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    let shell = f.launch("quickshell", &["-p", &s(qml)], "shell.log", false)?;
    let shell_pid = f.child_pid(shell);
    Ok((pointer, shell_pid))
}
