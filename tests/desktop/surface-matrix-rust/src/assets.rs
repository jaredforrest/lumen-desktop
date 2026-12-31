use super::*;
pub(super) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for item in WalkDir::new(from).follow_links(false).min_depth(1) {
        let item = item?;
        let dest = to.join(item.path().strip_prefix(from)?);
        if item.file_type().is_dir() {
            fs::create_dir_all(&dest)?;
        } else if item.file_type().is_symlink() {
            symlink(fs::read_link(item.path())?, &dest)?;
        } else {
            fs::copy(item.path(), &dest)?;
        }
    }
    Ok(())
}
pub(super) fn appearance(
    options: &Options,
    out: &Path,
    env: &mut Environment,
) -> Result<(PathBuf, PathBuf)> {
    let source = fs::canonicalize(&options.source)?;
    let shell_source = source.join("shell");
    let palette: Value =
        serde_json::from_slice(&fs::read(source.join("appearance/palette.json"))?)?;
    let appearance = out.join("appearance.json");
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette[options.theme.as_str()],
                    "preferences":{"mode":options.theme,"reduceMotion":true}}),
        )?,
    )?;
    env.insert("LUMEN_APPEARANCE_STATE".into(), path_string(&appearance));
    let fakebin = out.join("bin");
    fs::create_dir(&fakebin)?;
    symlink(env::current_exe()?, fakebin.join("lumen-calendar"))?;
    env.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            fakebin.display(),
            env.get("PATH").cloned().unwrap_or_default()
        ),
    );
    Ok((source, shell_source))
}
pub(super) fn isolate(source: &Path, out: &Path, env: &Environment) -> Result<(PathBuf, PathBuf)> {
    let assets = out.join("assets");
    copy_tree(source, &assets)?;
    let fixture = assets.join("shell");
    let isolate = call(
        FIXTURE_PROVIDERS,
        &["isolate", &path_string(&fixture), &path_string(out)],
        env,
    )?;
    let _: Value = serde_json::from_str(&isolate)?;
    Ok((assets, fixture))
}
pub(super) fn shell(shell_source: &Path, out: &Path, fixture: &Path) -> Result<()> {
    let documents = out.join("Documents");
    fs::create_dir(&documents)?;
    fs::write(documents.join("Example.txt"), "Fixture content")?;
    let original = fs::read_to_string(shell_source.join("shell.qml"))?;
    let windows = fixture.join("DesktopWindows.qml");
    let base = fs::read_to_string(&windows)?;
    fs::write(&windows, base.replacen(
        "ShellRoot {",
        "ShellRoot {\n    property alias auditSession: sessionOptions\n    property alias auditQuit: forceQuitDialog",
        1,
    ))?;
    let insert = include_str!("../surface-audit.qml.inc")
        .replace(
            "__DOCS__",
            &serde_json::to_string(&path_string(&documents))?,
        )
        .replace(
            "__EXAMPLE__",
            &serde_json::to_string(&path_string(&documents.join("Example.txt")))?,
        );
    let index = original
        .rfind('}')
        .ok_or("Shell QML root missing closing brace")?;
    fs::write(
        fixture.join("shell.qml"),
        format!("{}{}{}\n", &original[..index], insert, '}'),
    )?;
    Ok(())
}
pub(super) fn start(
    options: &Options,
    out: &Path,
    runtime: &Path,
    env: &mut Environment,
    fixture: &Path,
) -> Result<Children> {
    let mut config = String::from(
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\ndefault_border none\nfor_window \
            [app_id=\"org.quickshell\"] floating enable\n",
    );
    if options.native_frame == "on" {
        config.push_str("default_border normal 1\ndefault_floating_border normal 1\nfor_window \
            [app_id=\"org.quickshell\"] border normal 1\n");
    }
    let config_path = out.join("sway.conf");
    fs::write(&config_path, config)?;
    let mut children = Children(Vec::new());
    children.launch(
        &path_string(&options.sway),
        &["--unsupported-gpu", "-c", &path_string(&config_path)],
        env,
        &out.join("sway.log"),
    )?;
    let socket = wait("Sway socket", || {
        Ok(first_matching(runtime, "sway-ipc", ".lock"))
    })?;
    let wayland = wait("Wayland socket", || {
        Ok(first_matching(runtime, "wayland-", ".lock"))
    })?;
    env.insert("SWAYSOCK".into(), path_string(&socket));
    env.insert(
        "WAYLAND_DISPLAY".into(),
        wayland.file_name().unwrap().to_string_lossy().into_owned(),
    );
    children.launch(
        "quickshell",
        &["-p", &path_string(fixture)],
        env,
        &out.join("shell.log"),
    )?;
    Ok(children)
}
