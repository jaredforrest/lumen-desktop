use super::assets::*;
use super::*;
pub(super) fn inner(options: &Options) -> Result<()> {
    require(
        !options.output.exists(),
        format!("Output already exists: {}", options.output.display()),
    )?;
    fs::create_dir_all(&options.output)?;
    let out = fs::canonicalize(&options.output)?;
    let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
    let mut env = environment(options)?;
    let (source, shell_source) = appearance(options, &out, &mut env)?;
    let (assets, fixture) = isolate(&source, &out, &env)?;
    shell(&shell_source, &out, &fixture)?;
    let _children = start(options, &out, &runtime, &mut env, &fixture)?;
    let results = Audit {
        fixture: &fixture,
        out: &out,
        env: &env,
        options,
    }
    .collect()?;
    report(options, &out, &assets, results)
}
fn report(options: &Options, out: &Path, assets: &Path, results: Vec<Value>) -> Result<()> {
    let log = fs::read_to_string(out.join("shell.log"))?;
    for marker in [
        "WARN scene:",
        "ReferenceError:",
        "TypeError:",
        "Failed to load configuration",
        "Binding loop detected",
        "Cannot assign",
        "Cannot open:",
        "Error decoding:",
        "QML Image:",
        "Could not load icon",
    ] {
        require(
            !log.contains(marker),
            format!("Shell log contains {marker}: {log}"),
        )?;
    }
    let digest = digest_assets(&assets)?;
    let result = json!({"passed":true,"theme":options.theme,"renderer":"software","nativeFrame":options.native_frame,
            "sourceDigest":digest,"surfaces":results});
    fs::write(
        out.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    println!(
        "PASS surface matrix {} {}",
        options.theme, options.native_frame
    );
    Ok(())
}
fn environment(options: &Options) -> Result<Environment> {
    let printed = run_output(
        &path_string(&options.launcher),
        &["--print-env0"],
        &env::vars().collect(),
    )?;
    let mut env = printed
        .split(|v| *v == 0)
        .filter_map(|v| {
            v.iter().position(|byte| *byte == b'=').map(|at| {
                let (k, rest) = v.split_at(at);
                let v = &rest[1..];
                (
                    String::from_utf8_lossy(k).into_owned(),
                    String::from_utf8_lossy(v).into_owned(),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "1"),
        (
            "LUMEN_UNIFIED_OWNED_HEADERS",
            if options.native_frame == "on" {
                "0"
            } else {
                "1"
            },
        ),
    ] {
        env.insert(key.into(), value.into());
    }
    for key in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        env.remove(key);
    }
    Ok(env)
}
