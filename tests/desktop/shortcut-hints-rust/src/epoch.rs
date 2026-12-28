use super::*;
pub(super) fn previous(
    options: &Options,
    registry: &Path,
    config: &Path,
    envs: &Environment,
) -> Result<(Value, Value, PathBuf, Vec<u8>)> {
    let restored = install("rebound", options, registry, config)?;
    let prior = wait("Runtime witness before session replacement", || {
        let value = runtime_witness(&restored, envs)?;
        Ok((value["confirmed"] == true).then_some(value))
    })?;
    let previous_runtime = PathBuf::from(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime")?);
    let old_record = fs::read(previous_runtime.join("lumen-desktop/shortcuts-runtime.json"))?;
    Ok((restored, prior, previous_runtime, old_record))
}
pub(super) fn epoch(
    options: &Options,
    restored: &Value,
    prior: &Value,
    second_runtime: &Path,
    previous_runtime: &Path,
    old_record: Vec<u8>,
    envs: &Environment,
) -> Result<()> {
    let current = wait("Second actual compositor load witness", || {
        let value = runtime_witness(restored, envs)?;
        Ok((value["confirmed"] == true).then_some(value))
    })?;
    require(
        prior["result"]["epoch"]["pid"] != current["result"]["epoch"]["pid"],
        "Compositor session was not replaced",
    )?;
    fs::write(
        second_runtime.join("lumen-desktop/shortcuts-runtime.json"),
        old_record,
    )?;
    let stale = runtime_witness(restored, envs)?;
    require(
        stale["confirmed"] == false
            && stale["diagnostic"]
                .as_str()
                .is_some_and(|text| text.contains("another session")),
        "Old-session runtime record survived new manager epoch",
    )?;
    fs::write(
        options.output.join("session-epoch.json"),
        serde_json::to_vec_pretty(
            &json!({"previous":prior,"current":current,"carriedOldRecord":stale,
                "previousRuntime":previous_runtime,"secondRuntime":second_runtime}),
        )?,
    )?;
    Ok(())
}
pub(super) fn recover(restored: &Value, envs: &Environment) -> Result<()> {
    let publisher = restored["runtimeCommand"]
        .as_str()
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    call(publisher, &[restored["registry"].as_str().unwrap()], envs)?;
    require(
        runtime_witness(restored, envs)?["confirmed"] == true,
        "Current session witness could not recover",
    )?;
    Ok(())
}
