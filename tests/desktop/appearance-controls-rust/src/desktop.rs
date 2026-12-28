use super::*;

pub(super) fn compositor(
    root: &std::path::Path,
    sway_config: &std::path::Path,
    fixture: &mut Fixture,
) -> Result<()> {
    let sway = fixture.options.sway.display().to_string();
    let config = sway_config.display().to_string();
    fixture.launch(&sway, &["--unsupported-gpu", "-c", &config], "sway")?;
    wait("private compositor", || {
        Ok(fs::read_dir(root)?
            .filter_map(|entry| entry.ok())
            .any(|entry| entry.file_name().to_string_lossy().starts_with("sway-ipc")))
    })?;
    let socket = fs::read_dir(root)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("sway-ipc"))
        })
        .ok_or("Missing Sway socket")?;
    let display = fs::read_dir(root)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock"))
        .ok_or("Missing Wayland display")?;
    fixture
        .env
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.env.insert("WAYLAND_DISPLAY".into(), display);
    Ok(())
}

pub(super) fn shell(fixture: &mut Fixture) -> Result<()> {
    let qml_path = fixture.qml.display().to_string();
    let ui = fixture.launch("quickshell", &["-p", &qml_path], "ui")?;
    wait("appearance UI", || {
        fixture.state().map(|state| state.get("clicks").is_some())
    })?;
    require(fixture.procs[ui].alive()?, "Appearance UI exited")?;
    Ok(())
}

pub(super) fn controls(fixture: &Fixture) -> Result<()> {
    fixture.focus_key("focusButton", &["-k", "space"])?;
    require(
        fixture.state()?["clicks"] == 1,
        "Destructive button keyboard",
    )?;
    fixture.focus_key("focusCombo", &["-k", "Down", "-k", "Return"])?;
    require(fixture.state()?["index"] == 2, "Combo keyboard selection")?;
    require(
        fixture.ipc(&["colour"])?.starts_with("PASS"),
        "Colour alpha round trip",
    )?;
    Ok(())
}

pub(super) fn prompt(fixture: &Fixture) -> Result<()> {
    fixture.ipc(&["sessionShow", "reboot"])?;
    pause(300);
    fixture.screenshot("session-confirmation.png")?;
    fixture.call("swaymsg", &["[title=\"Session Options\"]", "focus"])?;
    fixture.key(&["-s", "200", "-k", "Escape"])?;
    require(
        fixture.state()?["sessionVisible"] == false && fixture.state()?["confirmed"] == "",
        "Session Escape",
    )?;
    Ok(())
}

pub(super) fn confirmation(fixture: &Fixture) -> Result<()> {
    fixture.ipc(&["sessionShow", "reboot"])?;
    pause(300);
    fixture.call("swaymsg", &["[title=\"Session Options\"]", "focus"])?;
    fixture.key(&["-s", "200", "-k", "Return"])?;
    require(
        fixture.state()?["sessionVisible"] == false && fixture.state()?["confirmed"] == "",
        "Session Return",
    )?;
    fixture.ipc(&["sessionShow", "logout"])?;
    fixture.ipc(&["sessionConfirm"])?;
    require(
        fixture.state()?["confirmed"] == "" && fixture.state()?["sessionVisible"] == true,
        "Unavailable session action",
    )?;
    fixture.key(&["-s", "200", "-k", "Escape"])?;
    Ok(())
}
