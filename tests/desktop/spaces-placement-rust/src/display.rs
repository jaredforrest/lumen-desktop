use super::*;
pub(super) fn assign(state: &Path, vars: &Environment) -> Result<String> {
    sway(&["create_output"], vars)?;
    wait("second output", || {
        Ok(sway(&["-t", "get_outputs"], vars)?
            .as_array()
            .and_then(|outputs| outputs.iter().find(|o| o["name"] == "HEADLESS-2").cloned()))
    })?;
    sway(
        &["workspace \"4\"; move workspace to output \"HEADLESS-2\""],
        vars,
    )?;
    let status = spaces(state, &["status"], vars)?;
    let display_id = status["outputs"]
        .as_object()
        .ok_or("Missing outputs")?
        .iter()
        .find(|(_, value)| *value == "HEADLESS-2")
        .map(|(key, _)| key.clone())
        .ok_or("Missing second output identity")?;
    spaces(
        state,
        &["assign", "wayland:spaces-display", "display", &display_id],
        vars,
    )?;
    Ok(display_id)
}
pub(super) fn placement(
    output_dir: &Path,
    children: &mut Children,
    vars: &Environment,
) -> Result<()> {
    sway(&["workspace \"1\""], vars)?;
    children.launch(
        "foot",
        &["--app-id=spaces-display", "sleep", "120"],
        vars,
        &output_dir.join("display.log"),
    )?;
    wait("assigned output", || {
        let tree = sway(&["-t", "get_tree"], vars)?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .find(|node| node["type"] == "output" && node["name"] == "HEADLESS-2")
            .and_then(|output| (!windows(output, "spaces-display").is_empty()).then_some(())))
    })?;
    Ok(())
}
pub(super) fn reconnect(state: &Path, vars: &Environment, display_id: &str) -> Result<()> {
    sway(&["output \"HEADLESS-2\" disable"], vars)?;
    pause(300);
    let disconnected = spaces(state, &["status"], vars)?;
    check(
        disconnected["outputs"].get(display_id).is_none(),
        "Disconnected display still present",
    )?;
    check(
        disconnected["assignments"]["wayland:spaces-display"]["target_id"] == display_id,
        "Display assignment was lost",
    )?;
    sway(&["output \"HEADLESS-2\" enable"], vars)?;
    wait("reconnected output", || {
        Ok(sway(&["-t", "get_outputs"], vars)?
            .as_array()
            .and_then(|outputs| {
                outputs
                    .iter()
                    .find(|o| o["name"] == "HEADLESS-2" && o["active"] == true)
                    .cloned()
            }))
    })?;
    check(
        spaces(state, &["status"], vars)?["outputs"]
            .get(display_id)
            .is_some(),
        "Display identity did not recover",
    )?;
    Ok(())
}
