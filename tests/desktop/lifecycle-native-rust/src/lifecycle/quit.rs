use super::*;

pub(super) fn cancel(f: &mut Fixture, first_client: usize) -> Result<()> {
    fs::write(f.options.output.join("choice"), "cancel")?;
    f.ipc("lifecycleAudit", "quit", &[])?;
    wait_true("cancel request reached app", || {
        Ok(app_state(f)?["requests"] == 1)
    })?;
    wait_true(
        "cancel clears pending",
        || Ok(state(f)?["pending"] == false),
    )?;
    require(
        f.processes[first_client].alive()?
            && app_state(f)?["documents"] == json!(["dirty first", "dirty second"]),
        "Cancel lost dirty documents",
    )?;
    require(
        !f.options.output.join("saved-0.txt").exists()
            && !f.options.output.join("saved-1.txt").exists(),
        "Cancel wrote documents",
    )?;
    Ok(())
}

pub(super) fn save_documents(f: &mut Fixture, first_client: usize) -> Result<()> {
    fs::write(f.options.output.join("choice"), "save")?;
    f.ipc("lifecycleAudit", "quit", &[])?;
    wait_true("saved app exit", || Ok(!f.processes[first_client].alive()?))?;
    wait_true("removed running app", || {
        Ok(state(f)?["apps"]
            .as_array()
            .is_some_and(|apps| !apps.iter().any(|app| app["appId"] == APP_ID)))
    })?;
    require(
        state(f)?["running"] == false,
        "Running state retained dead app",
    )?;
    require(
        fs::read_to_string(f.options.output.join("saved-0.txt"))? == "dirty first"
            && fs::read_to_string(f.options.output.join("saved-1.txt"))? == "dirty second",
        "Save contents changed",
    )?;
    Ok(())
}

pub(super) fn discard(
    f: &mut Fixture,
    client: &std::path::Path,
    output: &str,
    instance_ids: &Value,
) -> Result<()> {
    fs::remove_file(f.options.output.join("saved-0.txt"))?;
    fs::remove_file(f.options.output.join("saved-1.txt"))?;
    fs::remove_file(f.options.output.join("command"))?;
    let second_client = f.launch(client, &[output], "discard-client.log")?;
    wait_true("new independent process", || {
        Ok(app(f, Some(2), false)?.is_some_and(|app| app["instanceIds"] != *instance_ids))
    })?;
    fs::write(f.options.output.join("choice"), "discard")?;
    f.ipc("lifecycleAudit", "quit", &[])?;
    wait_true("discard app exit", || {
        Ok(!f.processes[second_client].alive()?)
    })?;
    require(
        !f.options.output.join("saved-0.txt").exists()
            && !f.options.output.join("saved-1.txt").exists(),
        "Discard wrote documents",
    )?;
    wait_true("running state gone", || Ok(state(f)?["running"] == false))?;
    Ok(())
}
