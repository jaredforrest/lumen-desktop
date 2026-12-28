use super::*;
pub(super) fn isolate(options: &Options, envs: &Environment) -> Result<(PathBuf, PathBuf)> {
    let assets_source = Path::new(
        envs.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Desktop asset path missing")?,
    );
    let assets = options.output.join("assets");
    copy_tree(assets_source, &assets)?;
    let source = assets.join("shell");
    let isolated = call(
        FIXTURE_PROVIDERS,
        &[
            "isolate",
            source.to_str().ok_or("Invalid source")?,
            options.output.to_str().ok_or("Invalid output")?,
        ],
        envs,
    )?;
    let _: Value = serde_json::from_str(&isolated)?;
    Ok((source, assets))
}
pub(super) fn scene(source: &Path, assets: &Path, envs: &Environment) -> Result<()> {
    let shell_qml = source.join("shell.qml");
    let original = fs::read_to_string(&shell_qml)?;
    let (head, tail) = original
        .rsplit_once('}')
        .ok_or("Shell root missing closing brace")?;
    fs::set_permissions(&shell_qml, fs::Permissions::from_mode(0o600))?;
    fs::write(
        &shell_qml,
        format!("{head}{}\n}}{tail}", include_str!("../shortcut-audit.qml")),
    )?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = Path::new(envs.get("XDG_STATE_HOME").ok_or("State home missing")?)
        .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent missing")?)?;
    fs::write(
        &appearance,
        json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}).to_string(),
    )?;
    Ok(())
}
pub(super) fn shell(
    options: &Options,
    source: &Path,
    children: &mut Children,
    envs: &Environment,
) -> Result<u32> {
    let shell = children.launch(
        "quickshell",
        &["-p", source.to_str().ok_or("Invalid source")?],
        envs,
        &options.output.join("shell.log"),
    )?;
    let shell_pid = children.0[shell].id();
    wait("effective registry readiness", || {
        let value = state(shell_pid, envs)?;
        Ok((value["ready"] == true && value["available"] == true).then_some(()))
    })?;
    Ok(shell_pid)
}
pub(super) fn client(
    options: &Options,
    children: &mut Children,
    envs: &Environment,
) -> Result<(u64, u64)> {
    let client = children.launch(
        "foot",
        &[
            "--app-id=lumen-shortcut-fixture",
            "--title=Shortcut Fixture",
            "sleep",
            "600",
        ],
        envs,
        &options.output.join("client.log"),
    )?;
    let target = wait("native fixture window", || window(envs))?;
    let id = target["id"].as_u64().ok_or("Window ID missing")?;
    let pid = target["pid"].as_u64().ok_or("Window PID missing")?;
    require(
        pid == children.0[client].id() as u64,
        "Shortcut target PID changed",
    )?;
    Ok((id, pid))
}
