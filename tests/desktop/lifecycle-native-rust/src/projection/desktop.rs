use super::*;

use std::path::Path;

pub(super) fn launch_shell(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    // Run the actual production QObject/broker/switcher path, not a synthetic
    // activation helper. Only disposable desktop entries and providers exist.
    let qml = f.qml.clone();
    f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop.log",
    )?;
    wait_true(
        "actual shell exact QObject and broker projection identities",
        || {
            let state = audit(f)?;
            save(&f.options.output.join("shell-readiness.json"), &state)?;
            Ok(state["available"] == true
                && state["observation"]["captures"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter().any(|r| r["conId"] == id)
                            && rows.iter().any(|r| r["conId"] == ordinary)
                    })
                && state["windows"].as_array().is_some_and(|rows| {
                    rows.iter().any(|r| {
                        r["foreignId"]
                            == view(f, id)
                                .ok()
                                .map(|n| n["foreign_toplevel_identifier"].clone())
                                .unwrap_or(Value::Null)
                    })
                }))
        },
    )?;
    Ok(())
}

pub(super) fn show(f: &mut Fixture, id: u64) -> Result<Value> {
    request(f, &format!("[con_id={id}] focus"), None)?;
    let before_desktop = f.tree()?;
    let origin_before_desktop = nodes(f)?
        .into_iter()
        .find(|n| n["type"] == "workspace" && n["name"] == "1")
        .ok_or("Desktop origin")?;
    request(f, "lumen_window show-desktop-on", None)?;
    let desktop_hidden = f.tree()?;
    save(
        &f.options.output.join("projected-show-desktop-hidden.json"),
        &json!({"before":before_desktop,"after":desktop_hidden,"workspace":current_workspace(f)?}),
    )?;
    Ok(origin_before_desktop)
}

pub(super) fn verify_hidden(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    require(
        view(f, id)?["lumen_state"]["desktop_hidden"] == true
            && view(f, id)?["visible"] == false
            && view(f, ordinary)?["visible"] == false
            && current_workspace(f)?["name"] == "2",
        "Show Desktop left projection visible or changed Space",
    )?;
    Ok(())
}

pub(super) fn restore(f: &mut Fixture, id: u64, origin_before_desktop: &Value) -> Result<()> {
    request(f, "lumen_window show-desktop-off", None)?;
    wait_true(
        "Show Desktop restores projected origin placement and focus",
        || {
            let origin_after = nodes(f)?
                .into_iter()
                .find(|n| n["type"] == "workspace" && n["name"] == "1")
                .ok_or("Restored desktop origin")?;
            save(
                &f.options
                    .output
                    .join("projected-show-desktop-restored.json"),
                &json!({"before":origin_before_desktop,"after":origin_after,"tree":f.tree()?,
                        "workspace":current_workspace(f)?}),
            )?;
            Ok(
                structural(origin_before_desktop) == structural(&origin_after)
                    && view(f, id)?["visible"] == true
                    && focused(f)? == id
                    && current_workspace(f)?["name"] == "2",
            )
        },
    )?;
    Ok(())
}

pub(super) fn minimize(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    let before_minimize = f.tree()?;
    request(f, &format!("[con_id={id}] lumen_window minimize"), None)?;
    let minimized = f.tree()?;
    save(
        &f.options.output.join("projected-minimize.json"),
        &json!({"before":before_minimize,"after":minimized,"workspace":current_workspace(f)?}),
    )?;
    require(
        current_workspace(f)?["name"] == "2",
        "Minimizing a projected view jumped to its structural origin",
    )?;
    request(f, &format!("[con_id={ordinary}] focus"), None)?;
    switch_restore(f, id, "global-projected-minimize-restore")?;
    require(
        current_workspace(f)?["name"] == "2" && view(f, id)?["lumen_state"]["minimised"] == false,
        "Global projected restore lost current Space or minimized state",
    )?;
    Ok(())
}

pub(super) fn fullscreen(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    request(f, &format!("[con_id={id}] lumen_window fullscreen"), None)?;
    wait_true(
        "projected foreground fullscreen ready before saved-state minimize",
        || Ok(view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == "1"),
    )?;
    request(f, &format!("[con_id={id}] lumen_window minimize"), None)?;
    request(f, &format!("[con_id={ordinary}] focus"), None)?;
    switch_restore(f, id, "global-saved-fullscreen-minimize-restore")?;
    require(
        view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == "1",
        "Global restore silently dropped saved fullscreen",
    )?;
    Ok(())
}

pub(super) fn unhide(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    request(f, &format!("[con_id={id}] lumen_window hide"), None)?;
    request(f, &format!("[con_id={ordinary}] focus"), None)?;
    let before_unhide = f.tree()?;
    request(f, &format!("[con_id={id}] lumen_window unhide"), None)?;
    let after_unhide = f.tree()?;
    save(
        &f.options
            .output
            .join("background-saved-fullscreen-unhide.json"),
        &json!({"before":before_unhide,"after":after_unhide,"workspace":current_workspace(f)?}),
    )?;
    require(
        view(f, id)?["fullscreen_mode"] == 1
            && focused(f)? == ordinary
            && current_workspace(f)?["name"] == "2",
        "Background restore lost fullscreen or stole focus/Space",
    )?;
    Ok(())
}

pub(super) fn switch_fullscreen(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    switch_restore(f, id, "global-restored-fullscreen-activation")?;
    request(f, &format!("[con_id={id}] lumen_window hide"), None)?;
    request(f, &format!("[con_id={ordinary}] focus"), None)?;
    switch_restore(f, id, "global-saved-fullscreen-hidden-restore")?;
    require(
        view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == "1",
        "Global hidden restore silently dropped saved fullscreen",
    )?;
    Ok(())
}

pub(super) fn restore_fullscreen(f: &mut Fixture, id: u64, ordinary: u64) -> Result<()> {
    switch_to(
        f,
        ordinary,
        "org.example.MruC",
        "global-away-from-focused-fullscreen",
        true,
    )?;
    require(
        view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == "2",
        "Switching away changed fullscreen or failed to reach ordinary source",
    )?;
    switch_restore(f, id, "global-back-to-focused-fullscreen")?;
    require(
        view(f, id)?["fullscreen_mode"] == 1 && current_workspace(f)?["name"] == "1",
        "Direct switch back lost fullscreen identity or origin",
    )?;
    request(f, &format!("[con_id={id}] lumen_window fullscreen"), None)?;
    Ok(())
}
