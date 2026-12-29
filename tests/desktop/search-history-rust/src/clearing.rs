use super::*;
pub(super) fn pending_disable(shell: &Managed, vars: &Environment, out: &Path) -> Result<()> {
    type_query(shell, vars, "Synthetic pre-disable pending intent")?;
    fs::write(out.join("hold-record"), "")?;
    command(
        &out.join("shell-ipc"),
        &["call", "desktop", "settings", "Search"],
        vars,
    )?;
    wait("held before disable", || {
        Ok(out.join("held-record").exists().then_some(()))
    })?;
    Ok(())
}
pub(super) fn preferences(shell: &Managed, vars: &Environment, appearance: &Path) -> Result<()> {
    let mut prefs: Value = serde_json::from_slice(&fs::read(appearance)?)?;
    prefs["searchPreferences"]["queryHistory"] = json!(false);
    save_json(appearance, &prefs)?;
    state_wait(shell, vars, "observed disable", |v| v["enabled"] == false)?;
    prefs["searchPreferences"]["queryHistory"] = json!(true);
    save_json(appearance, &prefs)?;
    state_wait(shell, vars, "observed reenable", |v| v["enabled"] == true)?;
    Ok(())
}
pub(super) fn disabled(
    shell: &Managed,
    vars: &Environment,
    out: &Path,
    history_path: &Path,
) -> Result<()> {
    fs::write(out.join("release-record"), "")?;
    wait("captured disable Clear completes", || {
        Ok(
            (state(shell, vars)?["busy"] == false && saved(history_path)? == json!([]))
                .then_some(()),
        )
    })?;
    require(!history_path.exists(), "Disabled history file survived")?;
    Ok(())
}
pub(super) fn pending_clear(shell: &Managed, vars: &Environment, out: &Path) -> Result<()> {
    for path in ["hold-record", "held-record", "release-record"] {
        fs::remove_file(out.join(path))?;
    }
    toggle(vars)?;
    state_wait(shell, vars, "new post-disable invocation", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    type_query(shell, vars, "Synthetic pre-clear pending intent")?;
    fs::write(out.join("hold-record"), "")?;
    command(
        &out.join("shell-ipc"),
        &["call", "desktop", "settings", "Search"],
        vars,
    )?;
    wait("held original record", || {
        Ok(out.join("held-record").exists().then_some(()))
    })?;
    Ok(())
}
pub(super) fn clear(
    shell: &Managed,
    vars: &Environment,
    pointer: &mut Managed,
    history_path: &Path,
) -> Result<()> {
    state_wait(shell, vars, "Search settings", |v| {
        v["settingsVisible"] == true && v["settingsPage"] == "Search" && v["settingsBusy"] == false
    })?;
    // The file can already be absent after disabling history. Wait for the
    // clear operation to retire the held record's generation before releasing it.
    let epoch = history_path.with_file_name("generation.json");
    let before = fs::read(&epoch)?;
    pointer_button("Clear Search History", shell, pointer, vars)?;
    wait("actual clear", || {
        Ok((state(shell, vars)?["settingsBusy"] == false
            && fs::read(&epoch)? != before
            && !history_path.exists())
        .then_some(()))
    })?;
    Ok(())
}
pub(super) fn retired(
    shell: &Managed,
    vars: &Environment,
    out: &Path,
    history_path: &Path,
) -> Result<()> {
    fs::write(out.join("release-record"), "")?;
    state_wait(shell, vars, "retired record completed", |v| {
        v["busy"] == false
    })?;
    require(!history_path.exists(), "Retired record recreated history")?;
    let held: Value = serde_json::from_slice(&fs::read(out.join("held-record"))?)?;
    require(
        held["generation"]
            .as_str()
            .is_some_and(|value| !value.is_empty()),
        "Held record generation missing",
    )?;
    Ok(())
}
pub(super) fn empty(
    shell: &Managed,
    vars: &Environment,
    pidfile: &Path,
    history_path: &Path,
) -> Result<()> {
    fs::write(pidfile, shell.0.id().to_string())?;
    state_wait(shell, vars, "post-clear replacement", |v| {
        v["menus"].as_array().is_some_and(|m| m.len() == 1)
    })?;
    toggle(vars)?;
    let restored = state_wait(shell, vars, "post-clear invocation", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    require(
        restored["history"] == json!([]) && saved(history_path)? == json!([]),
        "Cleared history returned after restart",
    )?;
    recall(vars, 1)?;
    require(state(shell, vars)?["query"] == "", "Retired query recalled")?;
    Ok(())
}
