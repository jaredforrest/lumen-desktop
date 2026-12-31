use super::*;
pub(super) fn setup(o: Opt) -> Result<Test> {
    let mut f = Session::new(&o.output, &o.launcher, &o.sway, "lumen-search-native-")?;

    configure(&mut f, &o);
    let docs = documents(&mut f)?;
    let (assets, gate, source) = install(&mut f)?;
    instrument(&f, &o, &source, &gate)?;
    let qml = appearance(&mut f, &assets)?;
    let (pointer, shell_pid) = start(&mut f, &o, &qml)?;
    let mut t = Test {
        f,
        o,
        docs,
        qml,
        pointer,
        window: 0,
        checks: Vec::new(),
    };
    wait("provider ready", 12, || {
        Ok(t.state()?["available"].as_bool().filter(|v| *v))
    })?;
    let node = wait("mapped launcher window", 12, || {
        Ok(tree_node(&t.f.tree()?, shell_pid))
    })?;
    t.window = node["id"].as_i64().ok_or("window id")?;
    t.f.call("swaymsg", &["-r", &format!("[con_id={}] focus", t.window)])?;
    wait("captured launcher focus", 12, || {
        Ok(tree_node(&t.f.tree()?, shell_pid).filter(|n| n["focused"] == true))
    })?;
    Ok(t)
}

fn configure(f: &mut Session, o: &Opt) {
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if o.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if o.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ]);
}
fn documents(f: &mut Session) -> Result<PathBuf> {
    let docs = f.root.path().join("Documents");
    fs::create_dir(&docs)?;
    f.set(
        "LUMEN_SEARCH_ROOTS",
        serde_json::to_string(&vec![s(&docs)])?,
    );
    for name in [
        "alpha one.txt",
        "beta two.txt",
        "retire three.txt",
        "neighbor four.txt",
        "quoted ; café.txt",
    ] {
        fs::write(docs.join(name), format!("Preview {name}"))?
    }
    png(&docs.join("picture.png"), [255, 0, 0])?;
    Ok(docs)
}
fn install(f: &mut Session) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let assets = f.out.join("assets");
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Desktop assets missing")?,
    );
    copy_tree(&installed, &assets)?;
    let source = assets.join("shell");
    let bin = f.root.path().join("bin");
    fs::create_dir(&bin)?;
    let exe = env::current_exe()?;
    symlink(&exe, bin.join("xdg-open"))?;
    let gate = f.out.join("search-gate");
    symlink(&exe, &gate)?;
    f.set(
        "PATH",
        format!(
            "{}:{}",
            bin.display(),
            f.env.get("PATH").cloned().unwrap_or_default()
        ),
    );
    f.set("SEARCH_AUDIT_OUTPUT", s(&f.out));
    Ok((assets, gate, source))
}
fn instrument(f: &Session, o: &Opt, source: &Path, gate: &Path) -> Result<()> {
    let qml_state = source.join("SearchState.qml");
    let original = fs::read_to_string(&qml_state)?;
    let needle = "command:[root.helper]";
    ensure(
        original.matches(needle).count() == 1,
        "SearchState provider command changed",
    )?;
    let replacement = format!(
        "command:[{},root.helper]",
        serde_json::to_string(&s(&gate))?
    );
    let modified = original.replace(needle, &replacement);
    fs::set_permissions(&qml_state, fs::Permissions::from_mode(0o600))?;
    fs::write(&qml_state, &modified)?;
    let provider = PathBuf::from(
        f.env
            .get("LUMEN_SEARCH_BIN")
            .ok_or("Search provider missing")?,
    );
    fs::write(
        f.out.join("manifest.json"),
        serde_json::to_vec_pretty(
            &json!({"launcher":s(&o.launcher),"originalProvider":s(&provider),"providerSha256":sha_file(&provider)?,
                    "originalStateSha256":sha_bytes(original.as_bytes()),
                    "modifiedStateSha256":sha_bytes(modified.as_bytes()),
                    "transformation":"Process command wraps exact installed helper with Rust response-delivery gate",
                    "roundtrip":modified.replace(&replacement,needle)==original}),
        )?,
    )?;
    Ok(())
}
fn appearance(f: &mut Session, assets: &Path) -> Result<PathBuf> {
    let palettes: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = f.root.path().join("state/lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palettes["font"],"palette":palettes["light"],"preferences":{
                        "mode":"light","reduceMotion":true}}),
        )?,
    )?;
    let qml = f.out.join("shell.qml");
    fs::write(&qml, include_str!("../../../shell.qml"))?;
    Ok(qml)
}
fn start(f: &mut Session, o: &Opt, qml: &Path) -> Result<(usize, u32)> {
    f.start_bus()?;
    let config = f.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1200x900\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
            no\ndefault_border none\nfor_window [app_id=\"org.quickshell\"] floating enable, move position 0 0\n",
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
    let shell = f.launch("quickshell", &["-p", &s(&qml)], "shell.log", false)?;
    let shell_pid = f.child_pid(shell);
    Ok((pointer, shell_pid))
}
