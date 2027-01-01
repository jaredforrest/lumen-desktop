use super::*;
impl Fixture {
    pub(super) fn new(opt: Opt) -> Result<Self> {
        namespace(&opt)?;
        let out = &opt.output;
        let mut env = environment(&opt)?;
        configure(&mut env, &opt)?;
        fonts(&mut env, &out, &opt)?;
        let assets = assets(&env, &out)?;
        let documents = Path::new("/home/fixture/Documents");
        fs::create_dir(documents)?;
        fs::write(
            documents.join("Document sample.txt"),
            "Self-authored disposable document.\n",
        )?;
        let qml = out.join("hierarchy.qml");
        let qml_text = fs::read_to_string("/source/tests/desktop/material_fixture/hierarchy.qml")?;
        fs::write(&qml, qml_text
            .replace("persistViewPreferences:true", "persistViewPreferences:false")
            .replace("ready:service.ready", "filesError:service.error,serviceReady:service.ready,serviceBusy:\
            service.busy,rowCount:service.rows.length,servicePath:service.path,ready:service.ready"))?;
        let palette: Value =
            serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
        let appearance = out.join("appearance.json");
        env.insert(
            "LUMEN_APPEARANCE_STATE".into(),
            appearance.display().to_string(),
        );
        let mut fixture = Self {
            opt,
            env,
            processes: Vec::new(),
            qml,
            appearance,
            palette,
            results: Vec::new(),
        };
        fixture.theme("light")?;
        Ok(fixture)
    }
}
fn namespace(opt: &Opt) -> Result<()> {
    ensure(
        // SAFETY: getuid has no arguments and reads this process’s real UID.
        unsafe { libc::getuid() } != 0 && env::var("HOME")? == "/home/fixture",
        "Private non-root home missing",
    )?;
    ensure(!Path::new("/.old-root").exists(), "Old root exposed")?;
    let homes = fs::read_dir("/home")?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect::<Vec<_>>();
    ensure(
        homes == [PathBuf::from("/home/fixture")],
        "Host home entered fixture",
    )?;
    let out = &opt.output;
    let mut ns = serde_json::Map::new();
    for name in ["user", "pid", "mnt", "net", "ipc", "uts"] {
        ns.insert(
            name.into(),
            json!(
                fs::read_link(format!("/proc/self/ns/{name}"))?
                    .display()
                    .to_string()
            ),
        );
    }
    save(
        &out.join("namespace-proof.json"),
        &json!({"namespaces":ns,"status":fs::read_to_string("/proc/self/status")?,
                "mounts":fs::read_to_string("/proc/self/mountinfo")?}),
    )?;
    Ok(())
}
fn environment(opt: &Opt) -> Result<Environment> {
    let mut env = env::vars().collect::<BTreeMap<_, _>>();
    let printed = Command::new(&opt.launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(&env)
        .output()?;
    ensure(printed.status.success(), "Launcher environment unavailable")?;
    for row in printed.stdout.split(|v| *v == 0) {
        if let Some(i) = row.iter().position(|v| *v == b'=') {
            env.insert(
                String::from_utf8(row[..i].to_vec())?,
                String::from_utf8(row[i + 1..].to_vec())?,
            );
        }
    }
    Ok(env)
}
fn configure(env: &mut Environment, opt: &Opt) -> Result<()> {
    for (k, v) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "1"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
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
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_LABEL", "Nearby Sharing"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
        ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe"),
    ] {
        env.insert(k.into(), v.into());
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
        "GLOBAL_MENU_PYTHON",
    ] {
        env.remove(key);
    }
    env.insert(
        "LIBGL_DRIVERS_PATH".into(),
        opt.mesa.join("lib/dri").display().to_string(),
    );
    env.insert(
        "__EGL_VENDOR_LIBRARY_FILENAMES".into(),
        opt.mesa
            .join("share/glvnd/egl_vendor.d/50_mesa.json")
            .display()
            .to_string(),
    );
    Ok(())
}
fn fonts(env: &mut Environment, out: &Path, opt: &Opt) -> Result<()> {
    let font = out.join("fonts.conf");
    fs::write(
        &font,
        format!(
            "<fontconfig><dir>{}</dir><cachedir>/home/fixture/.cache/fontconfig</cachedir></fontconfig>",
            opt.font.display()
        ),
    )?;
    env.insert("FONTCONFIG_FILE".into(), font.display().to_string());
    Ok(())
}
fn assets(env: &Environment, out: &Path) -> Result<PathBuf> {
    let pinned = PathBuf::from(
        env.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Pinned LUMEN_DESKTOP_ASSETS missing")?,
    );
    ensure(
        pinned.starts_with("/nix/store") && pinned.join("shell/FilesState.qml").is_file(),
        "Installed assets unavailable",
    )?;
    let assets = out.join("assets");
    copy_tree(&pinned, &assets)?;
    let mut changes = Vec::new();
    for (relative, old, new) in [
        (
            "shell/BrightnessControl.qml",
            "    id: root",
            "    id: root\n    readonly property alias materialAuditTip:brightnessTip",
        ),
        (
            "shell/BrightnessControl.qml",
            "running:root.visible;repeat:true;triggeredOnStart:true;",
            "running:false;repeat:true;triggeredOnStart:true;",
        ),
    ] {
        let path = assets.join(relative);
        let original = fs::read_to_string(&path)?;
        ensure(
            original.matches(old).count() == 1,
            format!("Isolated QML edit ambiguous: {relative}"),
        )?;
        let modified = original.replacen(old, new, 1);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        fs::write(&path, &modified)?;
        changes.push(json!({"path":relative,"originalSha256":shabytes(original.as_bytes()),
                    "modifiedSha256":shabytes(modified.as_bytes()),"old":old,"new":new}));
    }
    save(&out.join("provider-isolation.json"), &json!(changes))?;
    Ok(assets)
}
