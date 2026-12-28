use super::*;

pub(super) fn launch_desktop(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    let qml = f.qml.clone();
    let desktop = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().unwrap()],
        "desktop.log",
    )?;
    wait_true("lifecycle desktop entry", || Ok(state(f)?["entry"] == true))?;
    Ok((qml, desktop))
}

pub(super) fn initial_state(f: &mut Fixture) -> Result<Value> {
    wait_true("two client windows", || Ok(app_state(f)?["windows"] == 2))?;
    fs::write(
        f.options.output.join("native-tree.json"),
        f.call("swaymsg", &["-t", "get_tree"])?,
    )?;
    save(&f.options.output.join("initial-lifecycle.json"), &state(f)?)?;
    let initial = wait("running native app", || app(f, Some(2), false))?;
    let instance_ids = initial["instanceIds"].clone();
    require(
        state(f)?["running"] == true,
        "Initial running state missing",
    )?;
    Ok(instance_ids)
}

pub(super) fn hide_windows(
    f: &mut Fixture,
    first_client: usize,
    instance_ids: &Value,
) -> Result<()> {
    fs::write(f.options.output.join("command"), "hide all windows")?;
    wait_true("client zero windows", || Ok(app_state(f)?["windows"] == 0))?;
    let zero = wait("retained zero-window app", || app(f, None, true))?;
    require(
        zero["instanceIds"] == *instance_ids
            && f.processes[first_client].alive()?
            && state(f)?["running"] == true,
        "Zero-window process identity lost",
    )?;
    require(
        state(f)?["extras"]
            .as_array()
            .is_some_and(|extras| extras.contains(&json!(APP_ID))),
        "Dock extra missing",
    )?;
    wait_true("painted zero windows", || {
        painted_zero(f, "zero-windows.png")
    })?;
    Ok(())
}

pub(super) fn restart_observer(
    f: &mut Fixture,
    first_client: usize,
    instance_ids: &Value,
) -> Result<()> {
    require(
        state(f)?["recoveryAvailable"] == true,
        "Observer recovery unavailable",
    )?;
    f.ipc("lifecycleAudit", "restartObserver", &[])?;
    wait_true("observer unavailable during restart", || {
        Ok(state(f)?["available"] == false)
    })?;
    let recovered = wait("observer recovered same process", || app(f, None, true))?;
    require(
        recovered["instanceIds"] == *instance_ids
            && state(f)?["running"] == true
            && f.processes[first_client].alive()?,
        "Observer restart lost identity",
    )?;
    Ok(())
}

pub(super) fn restart_shell(
    f: &mut Fixture,
    desktop: usize,
    first_client: usize,
    qml: &std::path::Path,
    instance_ids: &Value,
) -> Result<()> {
    f.stop(desktop)?;
    require(
        f.processes[first_client].alive()?,
        "Shell restart exited external app",
    )?;
    f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().unwrap()],
        "desktop-restarted.log",
    )?;
    let recovered = wait("shell recovered same process", || app(f, None, true))?;
    require(
        recovered["instanceIds"] == *instance_ids
            && state(f)?["running"] == true
            && state(f)?["extras"]
                .as_array()
                .is_some_and(|extras| extras.contains(&json!(APP_ID))),
        "Shell restart lost zero-window identity",
    )?;
    wait_true("recovered painted zero windows", || {
        painted_zero(f, "recovered-zero-windows.png")
    })?;
    Ok(())
}

pub(super) fn reopen(f: &mut Fixture, first_client: usize, instance_ids: &Value) -> Result<()> {
    let picker: Value = serde_json::from_str(&f.ipc("desktop", "appSwitcher", &["begin"])?)?;
    require(
        picker["items"]
            .as_array()
            .is_some_and(|items| items.contains(&json!(APP_ID))),
        "Zero-window switcher item missing",
    )?;
    f.ipc("desktop", "appSwitcher", &["commit"])?;
    wait_true("switcher reopens two windows", || {
        Ok(app_state(f)?["windows"] == 2)
    })?;
    let reopened = wait("reopened same process", || app(f, Some(2), false))?;
    require(
        reopened["instanceIds"] == *instance_ids && f.processes[first_client].alive()?,
        "Switcher opened replacement process",
    )?;
    Ok(())
}
