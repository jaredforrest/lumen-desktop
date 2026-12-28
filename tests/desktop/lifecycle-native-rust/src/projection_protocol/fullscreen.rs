use super::*;

pub(super) fn launch_fixed(f: &mut Fixture) -> Result<(usize, u64, std::path::PathBuf, Value)> {
    let (fixed, fixed_id, fixed_log) = launch(f, true, "fixed-protocol")?;
    request(f, &operation(&view(f, fixed_id)?, true)?, None)?;
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={fixed_id}] focus"), None)?;
    let before = f.tree()?;
    Ok((fixed, fixed_id, fixed_log, before))
}

pub(super) fn verify_fixed(
    f: &mut Fixture,
    fixed: usize,
    fixed_id: u64,
    fixed_log: &std::path::Path,
    before: Value,
) -> Result<()> {
    request(
        f,
        &format!("[con_id={fixed_id}] lumen_window fullscreen"),
        Some("Window action is unavailable"),
    )?;
    let after = f.tree()?;
    save(
        &f.options.output.join("fixed-fullscreen-refusal.json"),
        &json!({"before":before,"after":after,"client":rows(fixed_log)?}),
    )?;
    require(
        before == after,
        "Unavailable fixed-window action changed Space/focus/native state",
    )?;
    f.stop(fixed)?;
    wait_true("fixed client removed", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == fixed_id))
    })?;
    Ok(())
}

pub(super) fn second_output(f: &mut Fixture) -> Result<()> {
    request(f, "workspace 2", None)?;
    request(f, "create_output", None)?;
    wait_true("second output for real output-directed request", || {
        let output: Value =
            serde_json::from_str(&f.call("swaymsg", &["-t", "get_outputs", "-r"])?)?;
        Ok(output
            .as_array()
            .is_some_and(|r| r.iter().any(|o| o["name"] == "HEADLESS-2")))
    })?;
    request(f, "output HEADLESS-2 position 1440 0", None)?;
    Ok(())
}

pub(super) fn project(f: &mut Fixture, id: u64, primary: u64) -> Result<Value> {
    request(f, &operation(&view(f, id)?, true)?, None)?;
    let origin = view(f, id)?["lumen_all_desktops"]["origin_workspace"].clone();
    request(f, "workspace 3", None)?;
    request(f, "move workspace to output HEADLESS-1", None)?;
    request(f, &format!("[con_id={primary}] focus"), None)?;
    require(
        view(f, id)?["lumen_all_desktops"]["projected"] == true
            && current_workspace(f)?["name"] == "3",
        "Background fullscreen fixture requires an off-origin projected target",
    )?;
    Ok(origin)
}

pub(super) fn modal(f: &mut Fixture, id: u64, client: usize, log: &std::path::Path) -> Result<()> {
    for (command, label) in [
        ("fullscreen none", "background-no-output"),
        ("fullscreen HEADLESS-1", "background-owner-output"),
        ("fullscreen HEADLESS-2", "background-other-output"),
    ] {
        unchanged(f, client, log, command, label)?;
    }
    send(f, client, log, "modal", "real-modal-child")?;
    wait_true("native modal-owner suspension", || {
        Ok(view(f, id)?["lumen_all_desktops"]["supported"] == false)
    })?;
    Ok(())
}

pub(super) fn reject_modal(
    f: &mut Fixture,
    primary: u64,
    id: u64,
    client: usize,
    log: &std::path::Path,
    origin: &Value,
) -> Result<()> {
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={primary}] focus"), None)?;
    unchanged(
        f,
        client,
        log,
        "fullscreen HEADLESS-1",
        "suspended-owner-output",
    )?;
    require(
        view(f, id)?["lumen_all_desktops"]["origin_workspace"] == *origin,
        "Suspended output request moved structural origin",
    )?;
    send(f, client, log, "unmodal", "remove-modal-child")?;
    wait_true("native modal owner eligible again", || {
        Ok(view(f, id)?["lumen_all_desktops"]["supported"] == true)
    })?;
    Ok(())
}

pub(super) fn foreground(
    f: &mut Fixture,
    client: usize,
    log: &std::path::Path,
    id: u64,
    origin: &Value,
) -> Result<()> {
    request(f, &format!("[con_id={id}] focus"), None)?;
    send(
        f,
        client,
        log,
        "fullscreen none",
        "foreground-native-fullscreen",
    )?;
    wait_true("native foreground fullscreen on retained origin", || {
        Ok(view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == origin["name"])
    })?;
    send(
        f,
        client,
        log,
        "unfullscreen",
        "foreground-native-unfullscreen",
    )?;
    wait_true("native fullscreen exited", || {
        Ok(view(f, id)?["fullscreen_mode"] == 0)
    })?;
    Ok(())
}

pub(super) fn explicit(f: &mut Fixture, id: u64, origin: &Value) -> Result<()> {
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={id}] focus"), None)?;
    request(f, &format!("[con_id={id}] fullscreen enable global"), None)?;
    require(
        view(f, id)?["fullscreen_mode"] == 2 && current_workspace(f)?["name"] == origin["name"],
        "Standard global fullscreen lost usable retained origin",
    )?;
    request(f, &format!("[con_id={id}] fullscreen disable"), None)?;
    require(
        view(f, id)?["lumen_all_desktops"]["origin_workspace"] == *origin,
        "Fullscreen exit rewrote structural origin",
    )?;
    Ok(())
}

pub(super) fn move_output(f: &mut Fixture, id: u64) -> Result<()> {
    let old = view(f, id)?;
    request(
        f,
        &format!("[con_id={id}] move container to output HEADLESS-2"),
        None,
    )?;
    wait_true("explicit output move updates native origin", || {
        Ok(view(f, id)?["lumen_all_desktops"]["origin_output"]["name"] == "HEADLESS-2")
    })?;
    let before_stale = f.tree()?;
    request(
        f,
        &operation(&old, false)?,
        Some("Projection witness unavailable"),
    )?;
    require(
        before_stale == f.tree()?,
        "Old output witness changed native tree",
    )?;
    Ok(())
}

pub(super) fn remove_output(f: &mut Fixture, id: u64) -> Result<()> {
    request(f, "output HEADLESS-2 disable", None)?;
    wait_true(
        "output removal preserves valid bounded fallback metadata",
        || {
            let node = view(f, id)?;
            Ok(node["lumen_all_desktops"]["enabled"] == true
                && node["lumen_all_desktops"]["origin_output"]["name"] == "HEADLESS-1"
                && lumen_window_policy::projection::parse(&node).is_ok())
        },
    )?;
    Ok(())
}
