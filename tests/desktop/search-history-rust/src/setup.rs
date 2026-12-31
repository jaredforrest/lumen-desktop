use super::*;
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)?.file_type();
        if kind.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?;
        } else if kind.is_dir() {
            copy_tree(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
            let mut p = fs::metadata(&to)?.permissions();
            p.set_mode(p.mode() | 0o200);
            fs::set_permissions(&to, p)?;
        } else {
            return Err(fail(format!("Unsupported asset {}", from.display())));
        }
    }
    Ok(())
}
pub(super) fn setup(
    options: &Options,
) -> Result<(BTreeMap<String, String>, PathBuf, PathBuf, PathBuf, Value)> {
    require(!options.output.exists(), "Fresh output directory required")?;
    fs::create_dir_all(&options.output)?;
    let out = &options.output;
    let mut vars = environment(options)?;
    let home = documents(&mut vars, out)?;
    let (assets_source, assets, source) = assets(out, &vars)?;
    let (appearance, search_policy) = defaults(&home, &assets, &mut vars)?;
    let mut transforms = shell(&source)?;
    let (invocation, router_path, router_text, systemctl_path) = router_source(options)?;
    let router = redirect(out, &router_text, &systemctl_path, &mut transforms)?;
    let entry = launcher(out, &invocation, &router_path, &router, &mut transforms)?;
    let history_hashes = history(&source, &assets_source, &mut vars, &mut transforms)?;
    save_json(
        &out.join("manifest.json"),
        &json!({"historySourceHashes":history_hashes,"launcher":options.launcher,"appLauncher":options.app_launcher,
                "transforms":transforms,"historyBackendUnmodified":true,"noClipboardOffers":true}),
    )?;
    Ok((vars, source, entry, appearance, search_policy))
}
fn environment(options: &Options) -> Result<Environment> {
    let mut vars = launcher_environment(&options.launcher)?;
    for (key, value) in [
        ("GSETTINGS_BACKEND", "memory"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("WLR_BACKENDS", "headless"),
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
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
fn documents(vars: &mut Environment, out: &Path) -> Result<PathBuf> {
    let home = PathBuf::from(vars.get("HOME").ok_or("Private HOME missing")?);
    let docs = home.join("Documents");
    fs::create_dir(&docs)?;
    vars.insert(
        "LUMEN_SEARCH_ROOTS".into(),
        serde_json::to_string(&[docs.display().to_string()])?,
    );
    vars.insert(
        "LUMEN_HISTORY_FIXTURE_OUTPUT".into(),
        out.display().to_string(),
    );
    Ok(home)
}
fn assets(out: &Path, vars: &Environment) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let assets_source = PathBuf::from(
        vars.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Packaged assets missing")?,
    );
    let assets = out.join("assets");
    copy_tree(&assets_source, &assets)?;
    let source = assets.join("shell");
    let provider = resolve(FIXTURE_PROVIDERS, vars)?;
    let isolated = command(
        &provider,
        &[
            "isolate",
            &source.display().to_string(),
            &out.display().to_string(),
        ],
        vars,
    )?;
    let _: Value = serde_json::from_str(&isolated)?;
    Ok((assets_source, assets, source))
}
fn defaults(home: &Path, assets: &Path, vars: &mut Environment) -> Result<(PathBuf, Value)> {
    let defaults = json!({"textScale":1,"mode":"light","accent":"blue","iconAppearance":"auto","switchToAppSpace":true,
        "dockMagnification":true,"reduceMotion":true,"reduceTransparency":false,"scrollbars":"auto",
            "increaseContrast":false,
        "sidebarIconSize":"medium","dockPins":null,"dockRecentApps":false,"dockIndicators":true,"dockFolders":[],
        "dockPosition":"bottom","dockAutoHide":false,"dockSize":48,"dockFiles":[]});
    let search_policy =
        json!({"queryHistory":true,"disabledProviders":["applications","files","actions"]});
    let policy = home.join("settings.json");
    save_json(
        &policy,
        &json!({"appearance":defaults,"search":search_policy}),
    )?;
    vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        policy.display().to_string(),
    );
    let palettes: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = home.join("state/lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent")?)?;
    save_json(
        &appearance,
        &json!({"font":palettes["font"],"palette":palettes["light"],"preferences":defaults,
                "searchPreferences":search_policy}),
    )?;
    Ok((appearance, search_policy))
}
use super::transforms::*;
