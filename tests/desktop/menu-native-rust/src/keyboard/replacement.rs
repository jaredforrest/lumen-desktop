use super::*;
pub(super) fn finish(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    exporter: usize,
) -> Result<Value> {
    hide(f, checks, exporter)?;
    exported_open(f)?;
    f.key(&["-k", "Down"])?;
    let stale_nested = wait("captured exporter generation", || f.named("Nested"))?;
    let old_token = state(f)?["bridge"]["token"].clone();
    retire(f, exporter)?;
    let replacement = start(f, &old_token)?;
    let _ = action(f, &stale_nested.reference);
    require(
        events(f)?.len() == 1 && path(f, &[])?,
        "Stale exporter reference dispatched",
    )?;
    activate(f, replacement)?;
    checks.push("Outside click and exporter/window replacement cancel stale intents; fresh assistive focus plus Return \
        dispatches once to the exact new owner");
    f.call(
        "grim",
        &[f.options.output.join("accepted.png").to_str().unwrap()],
    )?;
    exporter_status(f)
}
fn activate(f: &mut Fixture, replacement: usize) -> Result<()> {
    exported_open(f)?;
    let fresh = wait("replacement semantic row", || f.named("Checked Command"))?;
    require(f.focus(&fresh.reference)?, "Replacement row focus declined")?;
    wait_true("actual assistive row focus", || {
        Ok(f.named("Checked Command")?.is_some_and(|row| row.focused))
    })?;
    f.key(&["-k", "Return"])?;
    wait_true("Return dispatches to replacement generation", || {
        let events = events(f)?;
        Ok(events.len() == 2
            && events.last().is_some_and(|event| {
                event["id"] == 13 && event["pid"] == f.processes[replacement].pid()
            }))
    })?;
    Ok(())
}
fn retire(f: &mut Fixture, exporter: usize) -> Result<()> {
    f.stop(exporter)?;
    wait_true("exporter death cancels menu", || {
        let state = state(f)?;
        Ok(state["bridge"]["supported"] == false && state["exportPath"] == json!([]))
    })?;
    f.key(&["-k", "Return"])?;
    require(events(f)?.len() == 1, "Dead exporter command dispatched")?;
    Ok(())
}
fn start(f: &mut Fixture, old_token: &Value) -> Result<usize> {
    let exporter_bin = f.options.exporter.clone().ok_or("Exporter missing")?;
    let output = f.options.output.display().to_string();
    let replacement = f.launch(
        &exporter_bin,
        &["--output", &output],
        "replacement-exporter.log",
        false,
    )?;
    wait_true("replacement actual window", || {
        Ok(native(f)?.is_some_and(|node| node["pid"] == f.processes[replacement].pid()))
    })?;
    f.call("swaymsg", &["[title=\"Menu Exporter Fixture\"]", "focus"])?;
    wait_true("replacement owner and native identity", || {
        let state = state(f)?;
        Ok(state["bridge"]["supported"] == true && state["bridge"]["token"] != *old_token)
    })?;
    Ok(replacement)
}
fn hide(f: &mut Fixture, checks: &mut Vec<&'static str>, exporter: usize) -> Result<()> {
    exported_open(f)?;
    f.key(&["-k", "Down"])?;
    let old_token = state(f)?["bridge"]["token"].clone();
    exporter_call(f, "HideWindow", None)?;
    wait_true("native window loss while exporter lives", || {
        Ok(native(f)?.is_none() && path(f, &[])?)
    })?;
    require(
        f.processes[exporter].0.try_wait()?.is_none()
            && crate::harness::name_owned(&f.session, EXPORTER_NAME)?,
        "Exporter died on window hide",
    )?;
    remap(f, exporter, old_token)?;
    checks.push("Unmapping the invoking window cancels its menu even while the exporter stays alive; remapping \
        requires a new native token");

    Ok(())
}
fn remap(f: &mut Fixture, exporter: usize, old_token: Value) -> Result<()> {
    f.key(&["-k", "Return"])?;
    require(events(f)?.len() == 1, "Hidden window command dispatched")?;
    exporter_call(f, "ShowWindow", None)?;
    wait_true("same process remapped native window", || {
        Ok(native(f)?.is_some_and(|node| node["pid"] == f.processes[exporter].pid()))
    })?;
    f.call("swaymsg", &["[title=\"Menu Exporter Fixture\"]", "focus"])?;
    wait_true("new native window generation in same exporter", || {
        let state = state(f)?;
        Ok(state["bridge"]["supported"] == true && state["bridge"]["token"] != old_token)
    })?;
    Ok(())
}
