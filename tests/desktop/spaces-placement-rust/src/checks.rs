use super::display::*;
use super::*;
pub(super) fn inside(output_dir: &Path, launcher: &Path, compositor: &Path) -> Result<()> {
    fs::create_dir(output_dir)?;
    let mut vars = environment(launcher)?;
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Missing private runtime")?,
    );
    let state = output_dir.join("policy.json");
    let mut children = Children(Vec::new());
    start(output_dir, compositor, &runtime, &mut children, &mut vars)?;
    anchors(output_dir, &mut children, &vars)?;
    watcher(output_dir, &mut children, &state, &vars)?;
    third_window(output_dir, &mut children, &vars)?;
    ordering(&state, &vars)?;
    let display_id = assign(&state, &vars)?;
    placement(output_dir, &mut children, &vars)?;
    reconnect(&state, &vars, &display_id)?;
    fs::write(
        output_dir.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"newWindowsPlaced":2,"watcherRestartPersistence":true,"displayAssignment":true,"displayRemovalRetained":true,"displayReconnectRecovered":true,"recentOrderSeparateFromIdentity":true})
            )?
        ),
    )?;
    Ok(())
}
fn environment(launcher: &Path) -> Result<Environment> {
    let mut vars = launcher_env(launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("NO_AT_BRIDGE", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("GTK_A11Y", "none"),
    ] {
        vars.insert(key.into(), value.into());
    }
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
fn start(
    output_dir: &Path,
    compositor: &Path,
    runtime: &Path,
    children: &mut Children,
    vars: &mut Environment,
) -> Result<()> {
    fs::write(
        output_dir.join("sway.conf"),
        "output HEADLESS-1 resolution 1280x720\nseat seat0 fallback true\n",
    )?;
    let config = path(&output_dir.join("sway.conf"));
    children.launch(
        &path(compositor),
        &["--unsupported-gpu", "-c", &config],
        vars,
        &output_dir.join("sway.log"),
    )?;
    vars.insert(
        "SWAYSOCK".into(),
        path(&wait("compositor socket", || first(runtime, "sway-ipc."))?),
    );
    vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("Wayland display", || {
            Ok(first(runtime, "wayland-")?
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())))
        })?,
    );
    Ok(())
}
fn anchors(output_dir: &Path, children: &mut Children, vars: &Environment) -> Result<()> {
    sway(&["workspace \"1\""], vars)?;
    children.launch(
        "foot",
        &["--app-id=spaces-first", "sleep", "120"],
        vars,
        &output_dir.join("first.log"),
    )?;
    wait("first window", || {
        Ok((!windows(&sway(&["-t", "get_tree"], vars)?, "spaces-first").is_empty()).then_some(()))
    })?;
    sway(&["workspace \"2\""], vars)?;
    children.launch(
        "foot",
        &["--app-id=spaces-anchor", "sleep", "120"],
        vars,
        &output_dir.join("anchor.log"),
    )?;
    wait("anchor window", || {
        Ok((!windows(&sway(&["-t", "get_tree"], vars)?, "spaces-anchor").is_empty()).then_some(()))
    })?;
    sway(&["workspace \"1\""], vars)?;
    Ok(())
}
fn watcher(
    output_dir: &Path,
    children: &mut Children,
    state: &Path,
    vars: &Environment,
) -> Result<()> {
    let initial = spaces(state, &["status"], vars)?;
    let target = desktop_id(&initial, "2")?;
    spaces(
        state,
        &["assign", "wayland:spaces-editor", "desktop", &target],
        vars,
    )?;
    let state_text = path(state);
    let watcher = children.launch(
        "lumen-spaces",
        &["--state", &state_text, "watch"],
        vars,
        &output_dir.join("watch.log"),
    )?;
    pause(300);
    children.launch(
        "foot",
        &["--app-id=spaces-editor", "sleep", "120"],
        vars,
        &output_dir.join("editor.log"),
    )?;
    wait("first assigned editor", || {
        Ok(placed("spaces-editor", "2", 1, vars)?.then_some(()))
    })?;
    children.0[watcher].kill()?;
    children.0[watcher].wait()?;
    children.launch(
        "lumen-spaces",
        &["--state", &state_text, "watch"],
        vars,
        &output_dir.join("watch-restarted.log"),
    )?;
    pause(300);
    children.launch(
        "foot",
        &["--app-id=spaces-editor", "sleep", "120"],
        vars,
        &output_dir.join("editor-second.log"),
    )?;
    wait("second assigned editor", || {
        Ok(placed("spaces-editor", "2", 2, vars)?.then_some(()))
    })?;
    Ok(())
}
fn third_window(output_dir: &Path, children: &mut Children, vars: &Environment) -> Result<()> {
    sway(&["workspace \"3\""], vars)?;
    children.launch(
        "foot",
        &["--app-id=spaces-third", "sleep", "120"],
        vars,
        &output_dir.join("third.log"),
    )?;
    wait("third window", || {
        Ok((!windows(&sway(&["-t", "get_tree"], vars)?, "spaces-third").is_empty()).then_some(()))
    })?;
    for name in ["1", "2", "3"] {
        sway(&[&format!("workspace {name:?}")], vars)?;
        pause(200);
    }
    Ok(())
}
fn ordering(state: &Path, vars: &Environment) -> Result<()> {
    let before = spaces(state, &["status"], vars)?;
    let identities: BTreeMap<String, String> = ["1", "2", "3"]
        .iter()
        .map(|name| Ok((name.to_string(), desktop_id(&before, name)?)))
        .collect::<Result<_>>()?;
    check(
        order(&before)? == ["3", "2", "1"],
        "Recent desktop order changed",
    )?;
    spaces(state, &["ordering", "false"], vars)?;
    let ordered = spaces(state, &["status"], vars)?;
    check(
        order(&ordered)? == ["1", "2", "3"],
        "Fixed desktop order changed",
    )?;
    check(
        ["1", "2", "3"]
            .iter()
            .all(|name| desktop_id(&ordered, name).ok().as_ref() == identities.get(*name)),
        "Desktop identity changed",
    )?;
    Ok(())
}
