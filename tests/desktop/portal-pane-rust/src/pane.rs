use super::*;

pub(super) fn install(
    options: &Options,
    root: &Path,
    environment: BTreeMap<String, String>,
) -> Result<(BTreeMap<String, String>, PathBuf)> {
    let assets = fs::canonicalize(&options.assets)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = root.join("appearance.json");
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}),
        )?,
    )?;
    let mut environment = environment;
    environment.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    let fixture = root.join("shell.qml");
    fs::write(
        &fixture,
        include_str!("../fixture.qml").replace(
            "@SHELL_URI@",
            &format!("file://{}", assets.join("shell").display()),
        ),
    )?;
    Ok((environment, fixture))
}

pub(super) fn launch(
    root: &Path,
    environment: &BTreeMap<String, String>,
    fixture: &std::path::Path,
) -> Result<(PathBuf, std::process::ExitStatus)> {
    let qml_log = root.join("quickshell.log");
    let output = File::create(&qml_log)?;
    let mut qml = Command::new("quickshell")
        .args(["-p", fixture.to_str().ok_or("Invalid QML path")?])
        .env_clear()
        .envs(environment)
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::from(output))
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = qml.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            qml.kill()?;
            qml.wait()?;
            return Err(fail(format!(
                "Permission pane timed out: {}",
                fs::read_to_string(&qml_log)?
            )));
        }
        thread::sleep(Duration::from_millis(20));
    };
    Ok((qml_log, status))
}

pub(super) fn verify(qml_log: &std::path::Path, status: &std::process::ExitStatus) -> Result<()> {
    let output = fs::read_to_string(qml_log)?;
    if !status.success()
        || !output.contains("PORTAL_PANE_PASS")
        || [
            "PORTAL_PANE_FAIL",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|marker| output.contains(marker))
    {
        return Err(fail(format!("Permission pane failed: {output}")));
    }
    println!(
        "PASS real permission pane confirmation/cancel/stale-target transport on private provider"
    );
    Ok(())
}
