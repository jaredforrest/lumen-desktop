use super::*;

pub(super) fn launch(f: &mut Fixture, id: u64, owned: &[Value]) -> Result<(u64, u64, u64)> {
    let origin_sibling = owned
        .iter()
        .find(|n| n["id"] != id)
        .and_then(|n| n["id"].as_u64())
        .ok_or("Origin sibling")?;
    let folder = f.options.output.join("focus-client");
    fs::create_dir(&folder)?;
    let client = f.sibling("lifecycle-client")?;
    let process = f.launch(
        &client,
        &[
            folder.to_str().ok_or("Focus client path")?,
            "org.example.MruB",
            "--projection-input",
        ],
        "focus-client.log",
    )?;
    let pid = f.processes[process].0.id();
    let other = wait("two ordinary focus witnesses", || {
        let rows = nodes(f)?
            .into_iter()
            .filter(|n| n["pid"] == pid)
            .collect::<Vec<_>>();
        Ok((rows.len() == 2).then_some(rows))
    })?;
    let current = other[0]["id"].as_u64().ok_or("Current witness")?;
    let remote = other[1]["id"].as_u64().ok_or("Remote witness")?;
    Ok((origin_sibling, current, remote))
}

pub(super) fn configure(f: &mut Fixture) -> Result<()> {
    request(f, "create_output", None)?;
    wait_true("real second headless output", || {
        let outputs: Value =
            serde_json::from_str(&f.call("swaymsg", &["-t", "get_outputs", "-r"])?)?;
        Ok(outputs.as_array().is_some_and(|rows| {
            rows.iter()
                .any(|n| n["name"] == "HEADLESS-2" && n["active"] == true)
        }))
    })?;
    for command in [
        "output HEADLESS-2 resolution 1280x800",
        "output HEADLESS-2 position 1440 0",
        "workspace 3",
        "move workspace to output HEADLESS-2",
    ] {
        request(f, command, None)?;
    }
    Ok(())
}

pub(super) fn activate(f: &mut Fixture, remote: u64) -> Result<()> {
    request(
        f,
        &format!("[con_id={remote}] move container to workspace 3"),
        None,
    )?;
    request(f, &format!("[con_id={remote}] focus"), None)?;
    require(
        current_workspace(f)?["name"] == "3",
        "Remote witness not focused on second output",
    )?;
    Ok(())
}

pub(super) fn hide(f: &mut Fixture, id: u64, remote: u64) -> Result<()> {
    let before_hide = f.tree()?;
    request(f, &format!("[con_id={id}] lumen_window hide"), None)?;
    let hidden = f.tree()?;
    save(
        &f.options.output.join("unfocused-other-output-hide.json"),
        &json!({"before":before_hide,"after":hidden,"workspace":current_workspace(f)?}),
    )?;
    require(
        focused(f)? == remote
            && current_workspace(f)?["name"] == "3"
            && view(f, id)?["lumen_state"]["hidden"] == true,
        "Hiding an unfocused projection stole other-output focus",
    )?;
    request(f, &format!("[con_id={id}] lumen_window unhide"), None)?;
    require(
        focused(f)? == remote && current_workspace(f)?["name"] == "3",
        "Background projection restore stole other-output focus",
    )?;
    Ok(())
}

pub(super) fn show_desktop(f: &mut Fixture, id: u64, remote: u64) -> Result<()> {
    let before_desktop = f.tree()?;
    request(f, "lumen_window show-desktop-on", None)?;
    save(
        &f.options
            .output
            .join("other-output-show-desktop-hidden.json"),
        &json!({"before":before_desktop,"after":f.tree()?,"workspace":current_workspace(f)?}),
    )?;
    require(
        current_workspace(f)?["name"] == "3"
            && view(f, id)?["visible"] == false
            && view(f, remote)?["visible"] == false,
        "Show Desktop projection stole other-output desktop or stayed visible",
    )?;
    Ok(())
}

pub(super) fn restore_desktop(f: &mut Fixture, id: u64, remote: u64) -> Result<()> {
    request(f, "lumen_window show-desktop-off", None)?;
    wait_true("other-output Show Desktop focus restore", || {
        Ok(focused(f)? == remote
            && current_workspace(f)?["name"] == "3"
            && view(f, id)?["visible"] == true)
    })?;
    Ok(())
}

pub(super) fn close(
    f: &mut Fixture,
    id: u64,
    current: u64,
    remote: u64,
    origin_sibling: u64,
) -> Result<()> {
    request(f, &format!("[con_id={id}] focus"), None)?;
    require(
        current_workspace(f)?["name"] == "2",
        "Projected focus did not select effective output desktop",
    )?;
    let before_close = f.tree()?;
    request(f, &format!("[con_id={id}] kill"), None)?;
    wait_true("focused projection removed", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == id))
    })?;
    let after_close = f.tree()?;
    save(
        &f.options.output.join("focused-projection-close.json"),
        &json!({"before":before_close,"after":after_close,"workspace":current_workspace(f)?,"expectedCurrent":current,
                "originSibling":origin_sibling,"remote":remote}),
    )?;
    require(
        focused(f)? == current && current_workspace(f)?["name"] == "2",
        "Closing focused projection jumped to origin sibling instead of current ordinary witness",
    )?;
    Ok(())
}

pub(super) fn check_origin(f: &mut Fixture, origin_sibling: u64, remote: u64) -> Result<()> {
    require(
        view(f, origin_sibling)?["lumen_all_desktops"]["origin_workspace"]["name"] == "1"
            && view(f, remote)?["lumen_all_desktops"]["origin_workspace"]["name"] == "3",
        "Focused close relocated unrelated windows",
    )?;
    Ok(())
}
