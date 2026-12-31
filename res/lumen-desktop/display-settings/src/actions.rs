use super::{
    DisplayResult, Path, Value, apply_one, atomic, confirmation_live, fs, identity, json, lock,
    mode_string, now, output_data, pending_path, read, revert, setting, settings, start_guard,
    validate,
};
pub(super) fn handle(data: &Value) -> DisplayResult<Value> {
    let pending = pending_path()?;
    let action = data["action"].as_str().unwrap_or("status");
    if action == "status" {
        return status(&pending);
    }
    let _guard = lock(&pending)?;
    match action {
        "apply" => apply(&pending, data),
        "confirm" => confirm(&pending, data),
        "revert" => {
            revert(&pending, data["token"].as_str())?;
            Ok(json!({"ok":true}))
        }
        "forget" => {
            settings(&["set", "displays", "{}"])?;
            Ok(json!({"ok":true}))
        }
        _ => Err("Unknown display action".into()),
    }
}

fn status(pending: &Path) -> DisplayResult<Value> {
    let mut outputs = Vec::new();
    for screen in output_data()? {
        if screen["active"] != true || screen["current_mode"].is_null() {
            continue;
        }
        let mut item = setting(&screen)?;
        let mut modes = Vec::new();
        for mode in std::iter::once(&screen["current_mode"]).chain(
            screen["modes"]
                .as_array()
                .ok_or("Missing display modes")?
                .iter(),
        ) {
            let value = mode_string(mode)?;
            if !modes.contains(&value) {
                modes.push(value);
            }
        }
        item["modes"] = json!(modes);
        let label = [
            screen["make"].as_str().unwrap_or(""),
            screen["model"].as_str().unwrap_or(""),
        ]
        .join(" ")
        .trim()
        .to_owned();
        item["label"] = json!(if label.is_empty() {
            screen["name"].as_str().unwrap_or("")
        } else {
            &label
        });
        outputs.push(item);
    }
    let state = read(pending);
    let seconds = (state["deadline"].as_f64().unwrap_or(0.0) - now()?).max(0.0) as i64;
    Ok(
        json!({"outputs":outputs,"pending":state["token"].as_str().unwrap_or(""),"seconds":seconds,
                "saving":state["confirmed"] == true}),
    )
}

fn apply(pending: &Path, data: &Value) -> DisplayResult<Value> {
    if pending.exists() {
        return Err("Confirm or revert the pending display change first".into());
    }
    let outputs = output_data()?;
    let candidate = validate(data, &outputs)?;
    let token = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|error| error.to_string())?
        .trim()
        .replace('-', "");
    let previous = outputs
        .iter()
        .filter(|screen| screen["active"] == true && !screen["current_mode"].is_null())
        .map(setting)
        .collect::<DisplayResult<Vec<_>>>()?;
    atomic(
        pending,
        &json!({"token":token,"candidate":candidate,"previous":previous,"deadline":now()?+20.0}),
    )?;
    if let Err(error) = start_guard(&token) {
        let _ = fs::remove_file(pending);
        return Err(error);
    }
    if let Err(error) = apply_one(&candidate) {
        revert(pending, Some(&token))?;
        return Err(error);
    }
    Ok(json!({"pending":token,"seconds":20}))
}

fn confirm(pending: &Path, data: &Value) -> DisplayResult<Value> {
    let mut state = read(pending);
    if !confirmation_live(&state, data["token"].as_str(), now()?) {
        return Err("The confirmation period has expired".into());
    }
    let candidate = state["candidate"].clone();
    if !output_data()?
        .iter()
        .any(|screen| screen["active"] == true && identity(screen) == candidate["identity"])
    {
        return Err("The display disconnected; the change was not saved".into());
    }
    let mut layouts = settings(&["read"])?["displays"].clone();
    let name = candidate["name"]
        .as_str()
        .ok_or("Invalid display name")?
        .to_owned();
    layouts[&name] = candidate;
    state["confirmed"] = json!(true);
    atomic(pending, &state)?;
    if let Err(error) = settings(&["set", "displays", &layouts.to_string()]) {
        revert(pending, state["token"].as_str())?;
        return Err(error);
    }
    fs::remove_file(pending).map_err(|error| error.to_string())?;
    Ok(json!({"ok":true}))
}
