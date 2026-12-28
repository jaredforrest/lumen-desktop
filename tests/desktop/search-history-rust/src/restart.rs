use super::*;
pub(super) fn stale(shell: &Managed, vars: &Environment, out: &Path) -> Result<()> {
    state_wait(shell, vars, "replacement shell", |v| {
        v["menus"].as_array().is_some_and(|m| m.len() == 1)
    })?;
    toggle(vars)?;
    wait("stale PID fallback", || {
        Ok(out.join("fallback.jsonl").exists().then_some(()))
    })?;
    require(
        state(shell, vars)?["visible"] == false,
        "Stale PID retargeted new shell",
    )?;
    let fallback_text = fs::read_to_string(out.join("fallback.jsonl"))?;
    let last = fallback_text
        .lines()
        .last()
        .ok_or("No fallback arguments")?;
    require(
        serde_json::from_str::<Value>(last)? == json!(["-show", "drun"]),
        "Fallback arguments changed",
    )?;
    Ok(())
}
pub(super) fn restart(
    shell: &Managed,
    vars: &Environment,
    pidfile: &Path,
    second_pid: u32,
    expected: &Value,
) -> Result<()> {
    fs::write(pidfile, second_pid.to_string())?;
    toggle(vars)?;
    state_wait(shell, vars, "replacement invocation", |v| {
        v["visible"] == true && v["busy"] == false
    })?;
    require(
        state(shell, vars)?["history"] == *expected,
        "History missing after restart",
    )?;
    recall(vars, 1)?;
    state_wait(shell, vars, "persisted latest query", |v| {
        v["query"] == expected[0]
    })?;
    Ok(())
}
pub(super) fn single(shell: &Managed, vars: &Environment, expected: &Value) -> Result<()> {
    for _ in 0..expected.as_array().ok_or("Expected history array")?.len() {
        recall(vars, -1)?;
    }
    state_wait(shell, vars, "restore empty new draft", |v| v["query"] == "")?;
    toggle(vars)?;
    state_wait(shell, vars, "toggle close", |v| v["visible"] == false)?;
    toggle(vars)?;
    let toggled = state_wait(shell, vars, "toggle open", |v| v["visible"] == true)?;
    require(
        toggled["menus"]
            .as_array()
            .is_some_and(|menus| menus.iter().filter(|m| *m == "Launcher").count() == 1),
        "Multiple search surfaces",
    )?;
    Ok(())
}
