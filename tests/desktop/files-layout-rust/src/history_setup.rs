use super::*;

pub(super) fn environment(options: &Options) -> Result<BTreeMap<String, String>> {
    fs::create_dir(&options.output)?;
    let mut envs = launcher_environment(&options.launcher)?;
    setup::defaults(options, &mut envs);
    envs.insert("QT_LINUX_ACCESSIBILITY_ALWAYS_ON".into(), "0".into());
    if options.effects {
        for (key, value) in [
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ] {
            envs.insert(key.into(), value.into());
        }
    }
    Ok(envs)
}

pub(super) fn assets(
    options: &Options,
    envs: &mut BTreeMap<String, String>,
    folders: &BTreeMap<String, String>,
) -> Result<PathBuf> {
    setup::install_assets(options, envs)?;
    let qml = options.output.join("shell.qml");
    fs::write(
        &qml,
        include_str!("../history.qml").replace("__PATHS__", &serde_json::to_string(folders)?),
    )?;
    Ok(qml)
}

pub(super) fn launch(
    options: &Options,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<(usize, usize)> {
    let shell = children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    history_wait(fixture, "Files history initial rows", |state| {
        state["ready"] == true
    })?;
    history_select(fixture)?;
    fixture.screenshot("files-selected.png")?;
    let pointer = services::input(options, fixture, children)?;
    Ok((shell, pointer))
}

pub(super) fn seed(envs: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>> {
    let folders = setup::seed(envs)?;
    for name in ["First", "Second", "Third"] {
        let folder = Path::new(&folders[name]);
        for index in 0..600 {
            fs::write(folder.join(format!("document-{index:03}.txt")), "synthetic")?;
        }
    }
    Ok(folders)
}
