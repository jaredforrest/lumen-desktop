use super::*;
type Variables = Vec<(OsString, OsString)>;
fn launcher_environment(args: &Args, bin: &Path) -> Result<Variables> {
    let mut env = Vec::new();
    let printed = Command::new(&args.launcher).arg("--print-env0").output()?;
    if !printed.status.success() {
        return Err("Lumen launcher could not export its runtime environment".into());
    }
    let mut installed_path = env::var_os("PATH").unwrap_or_default();
    for record in printed
        .stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let entry = String::from_utf8(record.to_vec())?;
        if let Some((key, value)) = entry.split_once('=') {
            if key == "PATH" {
                installed_path = value.into();
            }
            env.push((key.into(), value.into()));
        }
    }
    env.push((
        "PATH".into(),
        format!("{}:{}", bin.display(), installed_path.to_string_lossy()).into(),
    ));
    Ok(env)
}
fn toggle_settings(args: &Args, env: &mut Variables) -> Result<()> {
    if matches!(args.mode, Mode::Toggle) {
        env.extend([
            ("QT_QPA_PLATFORM".into(), "offscreen".into()),
            ("QT_QUICK_BACKEND".into(), "software".into()),
            ("QT_QPA_PLATFORMTHEME".into(), "generic".into()),
            ("LUMEN_NATIVE_WINDOW_CONTROLS".into(), "0".into()),
            ("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into()),
            ("LUMEN_FILE_SERVICE".into(), "0".into()),
            ("LUMEN_LAUNCH_SCOPES".into(), "0".into()),
        ]);
        env.push((
            "FONTCONFIG_FILE".into(),
            fs::canonicalize(
                args.font_config
                    .as_ref()
                    .ok_or("toggle requires --font-config")?,
            )?
            .into(),
        ));
    }
    Ok(())
}
pub(super) fn build(args: &Args, bin: &Path, output: &Path) -> Result<Variables> {
    let mut env = launcher_environment(args, bin)?;
    env.extend([
        ("WLR_BACKENDS".into(), "headless".into()),
        ("WLR_RENDERER".into(), "pixman".into()),
        ("WLR_LIBINPUT_NO_DEVICES".into(), "1".into()),
        ("QT_QPA_PLATFORM".into(), "wayland".into()),
        ("GDK_BACKEND".into(), "wayland".into()),
        (
            "LUMEN_APPEARANCE_STATE".into(),
            output.join("appearance.json").into(),
        ),
        (
            "CALENDAR_FIXTURE_JSON".into(),
            output.join("fixture.json").into(),
        ),
    ]);
    if matches!(args.mode, Mode::Popover) {
        env.extend([
            ("HOME".into(), output.join("home").into()),
            ("CALENDAR_FIXTURE_MODE".into(), "popover".into()),
            ("LUMEN_COMPOSITOR_EFFECTS".into(), "0".into()),
            ("GLOBAL_MENU_ENABLED".into(), "0".into()),
            ("LUMEN_FILE_SERVICE".into(), "0".into()),
            ("LUMEN_LAUNCH_SCOPES".into(), "0".into()),
        ]);
    }
    for (key, suffix) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
    ] {
        env.push((key.into(), output.join(suffix).into()));
    }
    for (key, value) in [
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        env.push((key.into(), value.into()));
    }
    toggle_settings(args, &mut env)?;
    Ok(env)
}
