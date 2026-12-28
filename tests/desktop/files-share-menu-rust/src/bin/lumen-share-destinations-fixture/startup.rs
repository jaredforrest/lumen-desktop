use super::*;

pub(super) fn remove_helper(
    seams: &mut Vec<Value>,
    helper: &std::path::Path,
    state_path: &std::path::Path,
) -> Result<()> {
    let before = fs::read_to_string(state_path)?;
    replace_once(
        state_path,
        &before,
        &before.replace(
            &serde_json::to_string(helper)?,
            "\"/artifacts/nonexistent-helper\"",
        ),
        "Actual FailedToStart negative control",
        seams,
    )?;
    Ok(())
}

pub(super) fn startup_failure(
    values: &std::collections::BTreeMap<String, String>,
    out: &Path,
) -> Result<()> {
    let qml = out.join("startup-failure.qml");
    fs::write(&qml, include_str!("../../../share_startup_fixture.qml"))?;
    let output = Command::new("timeout")
        .args(["10s", "quickshell", "-p"])
        .arg(qml)
        .env_clear()
        .envs(values)
        .output()?;
    let log = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    fs::write(out.join("startup-failure.log"), &log)?;
    require(
        output.status.success(),
        &format!("Startup negative failed {log}"),
    )?;
    let startup: Value = serde_json::from_str(
        log.lines()
            .find_map(|line| line.split_once("SHARE_STARTUP_PASS ").map(|(_, r)| r))
            .ok_or("No startup result")?,
    )?;
    require(
        startup["terminalSignals"] == 1,
        "Exactly one terminal signal",
    )?;
    require(
        log.matches("Process failed to start").count() == 2,
        "Exactly two deliberate missing-helper warnings",
    )?;
    fs::write(
        out.join("startup-failure.json"),
        serde_json::to_vec_pretty(&startup)?,
    )?;
    Ok(())
}
