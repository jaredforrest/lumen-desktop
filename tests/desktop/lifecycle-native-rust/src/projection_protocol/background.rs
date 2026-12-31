use super::*;

pub(super) fn present(
    f: &mut Fixture,
    client: usize,
    log: &std::path::Path,
    primary: u64,
    owned_id: u64,
) -> Result<(Value, u64)> {
    send(f, client, log, "unmodal", "nonmodal-close")?;
    wait_true("nonmodal child retired", || {
        Ok(!nodes(f)?.iter().any(|n| n["id"] == owned_id))
    })?;
    request(f, "workspace 3", None)?;
    request(f, &format!("[con_id={primary}] focus"), None)?;
    let background_focus = focused(f)?;
    send(f, client, log, "modal", "background-modal-map")?;
    let background = wait("background modal child origin", || {
        Ok(nodes(f)?
            .into_iter()
            .find(|n| n["name"] == "Projection protocol 1"))
    })?;
    Ok((background, background_focus))
}

pub(super) fn verify(
    f: &mut Fixture,
    id: u64,
    background: &Value,
    background_focus: u64,
) -> Result<u64> {
    save(
        &f.options.output.join("background-modal-family.json"),
        &json!({"owner":view(f,id)?,"child":background,"current":current_workspace(f)?,"focus":focused(f)?,
                "expectedFocus":background_focus,"tree":f.tree()?}),
    )?;
    require(
        view(f, id)?["lumen_all_desktops"]["origin_workspace"]
            == background["lumen_all_desktops"]["origin_workspace"]
            && current_workspace(f)?["name"] == "3"
            && focused(f)? == background_focus,
        "Background family map split origin or stole active Space/focus",
    )?;
    let background_id = background["id"].as_u64().ok_or("Background modal id")?;
    Ok(background_id)
}

pub(super) fn launch_shell(f: &mut Fixture, background: &Value) -> Result<()> {
    let qml = f.qml.clone();
    f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "family-desktop.log",
    )?;
    wait_true("actual shell observes owned family QObjects", || {
        let state = audit(f)?;
        save(
            &f.options.output.join("family-shell-readiness.json"),
            &state,
        )?;
        Ok(state["available"] == true
            && state["windows"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|r| r["foreignId"] == background["foreign_toplevel_identifier"])
            }))
    })?;
    Ok(())
}

pub(super) fn choose(f: &mut Fixture) -> Result<()> {
    let choice: Value = serde_json::from_str(&f.ipc(
        "projectionAudit",
        "switchTo",
        &["org.example.ProjectionProtocol"],
    )?)?;
    save(
        &f.options.output.join("modal-global-switcher-choice.json"),
        &choice,
    )?;
    require(
        choice["missing"] != true,
        "Global switcher omitted suspended owned family",
    )?;
    Ok(())
}

pub(super) fn verify_choice(f: &mut Fixture, owner: &Value, background_id: u64) -> Result<()> {
    wait_true(
        "global switcher activates usable retained modal family",
        || {
            let state = audit(f)?;
            save(
                &f.options.output.join("modal-global-switcher-result.json"),
                &json!({"tree":f.tree()?,"audit":state,"focus":focused(f)?,"current":current_workspace(f)?}),
            )?;
            Ok(current_workspace(f)?["name"]
                == owner["lumen_all_desktops"]["origin_workspace"]["name"]
                && focused(f)? == background_id
                && view(f, background_id)?["visible"] == true)
        },
    )?;
    Ok(())
}
