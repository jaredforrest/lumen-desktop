use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let out = &options.output;
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let mut vars = environment(&options)?;
    let assets = appearance(&mut vars, out)?;
    let (folder, qml) = shell(&runtime, out, &mut vars)?;
    let _sway = compositor(&options, out, &runtime, &mut vars)?;
    let _shell = launch(out, &vars, &qml)?;
    let mut records = Vec::new();
    for name in ["Files", "Calendar"] {
        records.push(cases::check(&qml, &vars, out, &folder, name)?);
        sway_ipc(&vars, "focus output HEADLESS-1")?;
    }
    let source_revision = revision(&vars)?;
    let fixture_hash = sha256(include_bytes!("main.rs"));
    let provider_hash = sha256(&fs::read(env::current_exe()?)?);
    let result = json!({"passed":true,"cases":records,"source":source_revision,"launcher":options.launcher,
            "compositor":options.sway,
        "effects":options.effects,"nativeFrame":if options.native_frame{"on"}
        else{"off"},"fixtureSha256":fixture_hash,"fixtureSourcesSha256":provenance::hashes(),
            "providerSha256":provider_hash,
        "assetsSha256":asset_hashes(&assets)?});
    save_json(&out.join("result.json"), &result)?;
    println!("PASS consumer fit");
    Ok(())
}
fn environment(options: &Options) -> Result<Environment> {
    let mut vars = launcher_environment(&options.launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" },
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if options.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "1"),
        (
            "LUMEN_UNIFIED_OWNED_HEADERS",
            if options.native_frame { "0" } else { "1" },
        ),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
fn appearance(vars: &mut Environment, out: &Path) -> Result<PathBuf> {
    let assets = out.join("assets");
    copy_tree(
        Path::new(
            vars.get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Packaged assets missing")?,
        ),
        &assets,
    )?;
    let palettes: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = out.join("appearance.json");
    save_json(
        &appearance,
        &json!({"font":palettes["font"],"palette":palettes["dark"],"preferences":{"reduceMotion":true,
                    "reduceTransparency":true}}),
    )?;
    vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    Ok(assets)
}
fn shell(runtime: &Path, out: &Path, vars: &mut Environment) -> Result<(PathBuf, PathBuf)> {
    let folder = runtime.join("Synthetic");
    fs::create_dir(&folder)?;
    fs::write(
        folder.join("selected.txt"),
        "Synthetic preview preserved across display changes.\n",
    )?;
    let bin = out.join("bin");
    fs::create_dir(&bin)?;
    let provider = bin.join("lumen-calendar");
    symlink(env::current_exe()?, &provider)?;
    let path = vars.get("PATH").ok_or("Packaged PATH missing")?.clone();
    vars.insert("PATH".into(), format!("{}:{path}", bin.display()));
    let qml = out.join("shell.qml");
    let source = fs::read_to_string(package_share()?.join("fixture.qml"))?;
    fs::write(
        &qml,
        source.replace(
            "@FOLDER@",
            &serde_json::to_string(&folder.display().to_string())?,
        ),
    )?;
    Ok((folder, qml))
}
fn compositor(
    options: &Options,
    out: &Path,
    runtime: &Path,
    vars: &mut Environment,
) -> Result<Managed> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        format!(
            "font sans 10\noutput HEADLESS-1 resolution 1920x1440 position 0 0 scale 1\noutput HEADLESS-2 resolution \
                1000x700 position 1920 0 scale 1.25\noutput * bg #29445b solid_color\nfor_window [all] floating \
                enable\ndefault_floating_border {}\n",
            if options.native_frame {
                "normal 1"
            } else {
                "pixel 0"
            }
        ),
    )?;
    let _sway = Managed::launch(
        &options.sway,
        &[
            "-d",
            "--unsupported-gpu",
            "-c",
            &config.display().to_string(),
        ],
        vars,
        &out.join("compositor.log"),
    )?;
    let socket = wait("private compositor", || {
        first_file(runtime, "sway-ipc.", "")
    })?;
    vars.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("private display", || {
        first_file(runtime, "wayland-", ".lock")
    })?;
    vars.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display name")?
            .to_string_lossy()
            .into(),
    );
    sway_ipc(vars, "lumen_window margins disable")?;
    sway_ipc(vars, "focus output HEADLESS-1")?;
    Ok(_sway)
}
fn launch(out: &Path, vars: &Environment, qml: &Path) -> Result<Managed> {
    let _shell = Managed::launch(
        &resolve("quickshell", vars)?,
        &["-p", &qml.display().to_string()],
        vars,
        &out.join("shell.log"),
    )?;
    wait("Files window", || {
        Ok(state(qml, vars, "Files")
            .ok()
            .and_then(|value| value["window"].is_object().then_some(())))
    })?;
    Ok(_shell)
}
fn revision(vars: &Environment) -> Result<String> {
    let source_revision = command(
        &resolve("git", vars)?,
        &[
            "-C",
            &env::current_dir()?.display().to_string(),
            "rev-parse",
            "HEAD",
        ],
        vars,
    )?;
    Ok(source_revision)
}
