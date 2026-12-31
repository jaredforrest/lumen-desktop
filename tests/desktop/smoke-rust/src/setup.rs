use super::*;
pub(super) fn setup(opt: Options) -> Result<Driver> {
    let exported = launcher_environment(&opt.launcher)?;
    let (run, assets) = assets(&opt, &exported)?;
    let (mut vars, runtime) = environment(&exported)?;
    configure(&opt, &run, &runtime, &mut vars);
    isolate(&run, &assets, &mut vars)?;
    if opt.desktop_widgets {
        let widget = run.join("state/lumen-desktop/session/notification-centre.json");
        fs::create_dir_all(widget.parent().ok_or("Widget state parent")?)?;
        save_json(
            &widget,
            &json!({"desktopVisible":true,"desktopStyle":"agenda","desktopColor":"monochrome",
                    "positions":{"HEADLESS-1":{"x":0.1,"y":0.2}}}),
        )?;
    }
    Ok(Driver {
        opt,
        run,
        runtime,
        assets,
        vars,
        processes: Vec::new(),
        keyboard: RefCell::new(None),
    })
}
pub(super) fn assets(
    opt: &Options,
    exported: &BTreeMap<String, String>,
) -> Result<(PathBuf, PathBuf)> {
    let source_assets = if let Some(path) = &opt.assets {
        fs::canonicalize(path)?
    } else {
        fs::canonicalize(
            Path::new(
                exported
                    .get("LUMEN_DESKTOP_ASSETS")
                    .ok_or("Launcher assets missing")?,
            )
            .join("shell"),
        )?
    };
    let run = opt.output.clone();
    fs::create_dir(&run)?;
    let copied_assets = run.join("assets");
    copy_tree(
        source_assets.parent().ok_or("Assets have no parent")?,
        &copied_assets,
    )?;
    let assets = copied_assets.join(source_assets.file_name().ok_or("Assets have no name")?);
    if let Some(wallpaper) = env::var_os("LUMEN_RELEASE_WALLPAPER") {
        fs::set_permissions(
            assets.join("wallpaper.png"),
            fs::Permissions::from_mode(0o644),
        )?;
        fs::copy(wallpaper, assets.join("wallpaper.png"))?;
    }
    Ok((run, assets))
}
fn environment(exported: &BTreeMap<String, String>) -> Result<(BTreeMap<String, String>, PathBuf)> {
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    for key in [
        "PATH",
        "GLOBAL_MENU_PYTHON",
        "GLOBAL_MENU_BRIDGE",
        "QT_PLUGIN_PATH",
        "QML_IMPORT_PATH",
        "QT_QPA_PLATFORMTHEME",
        "QT_LINUX_ACCESSIBILITY_ALWAYS_ON",
        "LUMEN_FILE_JOBS_BIN",
        "LUMEN_DISPLAY_SPACES_BIN",
        "LUMEN_NOTIFICATION_HELPER",
        "LUMEN_NEARBY_SHARING_LABEL",
        "LUMEN_SEARCH_BIN",
    ] {
        if let Some(value) = exported.get(key) {
            vars.insert(key.into(), value.clone());
        }
    }
    let runtime = PathBuf::from(vars.get("XDG_RUNTIME_DIR").ok_or("No private runtime")?);
    Ok((vars, runtime))
}
fn configure(opt: &Options, run: &Path, runtime: &Path, vars: &mut BTreeMap<String, String>) {
    for (key, value) in [
        ("XDG_RUNTIME_DIR", runtime.display().to_string()),
        ("XDG_CONFIG_HOME", run.join("config").display().to_string()),
        ("XDG_STATE_HOME", run.join("state").display().to_string()),
        ("XDG_CACHE_HOME", run.join("cache").display().to_string()),
        ("XDG_DATA_HOME", run.join("data").display().to_string()),
        ("WLR_BACKENDS", "headless".into()),
        (
            "WLR_RENDERER",
            if opt.effects { "gles2" } else { "pixman" }.into(),
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects && !opt.hardware_renderer {
                "1"
            } else {
                "0"
            }
            .into(),
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1".into()),
        (
            "LIBGL_ALWAYS_SOFTWARE",
            if opt.hardware_renderer { "0" } else { "1" }.into(),
        ),
        ("WLR_LIBINPUT_NO_DEVICES", "1".into()),
        ("QT_QPA_PLATFORM", "wayland".into()),
        ("GDK_BACKEND", "wayland".into()),
        ("LUMEN_FILE_SERVICE", "0".into()),
        ("LUMEN_LAUNCH_SCOPES", "0".into()),
        ("LUMEN_NEARBY_SHARING_PROVIDER", "".into()),
        ("GLOBAL_MENU_ENABLED", "0".into()),
        ("QT_ACCESSIBILITY", "0".into()),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0".into()),
        ("NO_AT_BRIDGE", "1".into()),
        ("GTK_A11Y", "none".into()),
    ] {
        vars.insert(key.into(), value);
    }
    if !opt.effects {
        vars.insert("QT_QUICK_BACKEND".into(), "software".into());
    }
    for key in [
        "AT_SPI_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
    ] {
        vars.remove(key);
    }
}
fn isolate(run: &Path, assets: &Path, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let docs = run.join("Documents");
    fs::create_dir(&docs)?;
    write(&docs.join("example.txt"), "US English preview fixture")?;
    vars.insert(
        "LUMEN_SEARCH_ROOTS".into(),
        json!([docs.display().to_string()]).to_string(),
    );
    let fixture_bin = run.join("bin");
    fs::create_dir(&fixture_bin)?;
    let provider = resolve_command(
        Path::new("lumen-fixture-providers"),
        vars.get("PATH").ok_or("PATH missing")?,
    )?;
    let isolated = Command::new(&provider)
        .args([
            "isolate",
            assets.to_str().ok_or("Bad assets path")?,
            run.to_str().ok_or("Bad output path")?,
        ])
        .env_clear()
        .envs(&*vars)
        .output()?;
    require(
        isolated.status.success(),
        format!(
            "Provider isolation failed: {}",
            String::from_utf8_lossy(&isolated.stderr)
        ),
    )?;
    let _: Value = serde_json::from_slice(&isolated.stdout)?;
    calendar(&fixture_bin, vars)
}
fn calendar(fixture_bin: &Path, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let calendar = fs::canonicalize(resolve_command(
        Path::new("lumen-fixture-calendar"),
        vars.get("PATH").ok_or("PATH missing")?,
    )?)?;
    require(
        calendar.starts_with("/nix/store") && calendar.is_file(),
        "Pinned Rust calendar fixture required",
    )?;
    symlink(calendar, fixture_bin.join("lumen-calendar"))?;
    vars.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            fixture_bin.display(),
            vars.get("PATH").ok_or("PATH missing")?
        ),
    );
    Ok(())
}
