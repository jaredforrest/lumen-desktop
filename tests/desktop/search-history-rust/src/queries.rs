use super::*;
pub(super) fn initial(shell: &Managed, vars: &Environment, history_path: &Path) -> Result<()> {
    state_wait(shell, vars, "shell", |v| {
        v["menus"].as_array().is_some_and(|m| m.len() == 1)
    })?;
    require(
        state(shell, vars)?["visible"] == false && saved(history_path)? == json!([]),
        "Initial history not empty",
    )?;
    toggle(vars)?;
    state_wait(shell, vars, "installed invocation", |v| {
        v["visible"] == true && v["enabled"] == true && v["busy"] == false
    })?;
    Ok(())
}
pub(super) fn dismiss(shell: &Managed, vars: &Environment, history_path: &Path) -> Result<()> {
    type_query(shell, vars, "Synthetic first query")?;
    keys(vars, &["-k", "Escape"])?;
    wait("first deliberate record", || {
        Ok((state(shell, vars)?["visible"] == false
            && saved(history_path)? == json!(["Synthetic first query"]))
        .then_some(()))
    })?;
    toggle(vars)?;
    state_wait(shell, vars, "reopen", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    type_query(shell, vars, "Synthetic second query")?;
    keys(vars, &["-k", "Escape"])?;
    wait("second deliberate record", || {
        Ok(
            (saved(history_path)? == json!(["Synthetic second query", "Synthetic first query"]))
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn older(shell: &Managed, vars: &Environment) -> Result<()> {
    toggle(vars)?;
    state_wait(shell, vars, "history loaded", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    type_query(shell, vars, "Synthetic draft")?;
    recall(vars, 1)?;
    state_wait(shell, vars, "latest history", |v| {
        v["query"] == "Synthetic second query"
    })?;
    recall(vars, 1)?;
    state_wait(shell, vars, "older history", |v| {
        v["query"] == "Synthetic first query"
    })?;
    recall(vars, 1)?;
    require(
        state(shell, vars)?["query"] == "Synthetic first query",
        "Recall exceeded oldest",
    )?;
    Ok(())
}
pub(super) fn newer(shell: &Managed, vars: &Environment) -> Result<()> {
    recall(vars, -1)?;
    state_wait(shell, vars, "newer history", |v| {
        v["query"] == "Synthetic second query"
    })?;
    recall(vars, -1)?;
    state_wait(shell, vars, "restored draft", |v| {
        v["query"] == "Synthetic draft"
    })?;
    recall(vars, -1)?;
    require(
        state(shell, vars)?["query"] == "Synthetic draft",
        "Recall exceeded draft",
    )?;
    Ok(())
}
pub(super) fn draft(vars: &Environment, history_path: &Path) -> Result<Value> {
    keys(vars, &["-k", "Escape"])?;
    wait("record restored draft", || {
        Ok((saved(history_path)?[0] == "Synthetic draft").then_some(()))
    })?;
    let expected = saved(history_path)?;
    Ok(expected)
}
pub(super) fn clipboard(
    shell: &Managed,
    vars: &Environment,
    history_path: &Path,
    expected: &Value,
) -> Result<()> {
    toggle(vars)?;
    state_wait(shell, vars, "clipboard category", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    keys(vars, &["-M", "ctrl", "4", "-m", "ctrl"])?;
    state_wait(shell, vars, "clipboard category selected", |v| {
        v["provider"] == "Clipboard"
    })?;
    type_query(shell, vars, "Synthetic excluded clipboard query")?;
    keys(vars, &["-k", "Escape"])?;
    state_wait(shell, vars, "clipboard dismissed", |v| {
        v["visible"] == false
    })?;
    require(
        saved(history_path)? == *expected,
        "Clipboard query was recorded",
    )?;
    Ok(())
}
pub(super) fn privacy(history_path: &Path) -> Result<u32> {
    let mode = fs::metadata(history_path)?.permissions().mode() & 0o777;
    require(
        mode == 0o600
            && fs::metadata(history_path.parent().ok_or("History parent")?)?
                .permissions()
                .mode()
                & 0o777
                == 0o700,
        "Private history mode incorrect",
    )?;
    Ok(mode)
}
