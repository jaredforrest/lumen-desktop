use super::*;

pub(super) type Report = (&'static str, Value, Value);

pub(super) fn gui_reports(gui_paths: &[PathBuf]) -> Result<Vec<Report>> {
    let mut gui = Vec::new();
    for path in gui_paths {
        let (value, reference) = load(path)?;
        if value.get("passed") != Some(&Value::Bool(true)) {
            return Err("GUI report did not pass".into());
        }
        let executable = value
            .pointer("/facts/native/executable")
            .and_then(Value::as_str)
            .unwrap_or("");
        let matches = PROVIDERS
            .iter()
            .filter(|(_, _, name, _)| executable.contains(&format!("/.{name}-native")))
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err("GUI provider identity is not exact".into());
        }
        gui.push((matches[0].0, value, reference));
    }
    Ok(gui)
}

pub(super) fn observations(
    (cli, cli_reference): (&Value, &Value),
    gui: &[Report],
    capability: &str,
    app: &str,
    extension: &str,
) -> Vec<Value> {
    let mut observations = Vec::new();
    for observed in cli
        .get("capabilities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if observed.get("id").and_then(Value::as_str) != Some(capability) {
            continue;
        }
        let action = observed.get("action").and_then(Value::as_str).unwrap_or("");
        if capability == "APP-OFFICE-05" && !action.starts_with(&format!("{app} ")) {
            continue;
        }
        if capability == "WF-OFFICE-01" && !action.starts_with(&format!("{extension} ")) {
            continue;
        }
        observations
            .push(json!({"kind": "cli_action", "evidence": cli_reference, "result": observed}));
    }
    if capability == "WF-OFFICE-01" {
        for (gui_app, value, reference) in gui {
            if *gui_app == app {
                for check in value
                    .get("checks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    observations.push(json!({"kind": "native_action", "evidence": reference,
                                "result": {"action": check, "status": "fixture_verified"}}));
                }
            }
        }
    }
    observations
}
