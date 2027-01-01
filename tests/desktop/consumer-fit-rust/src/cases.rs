use super::*;
pub(super) fn check(
    qml: &Path,
    vars: &Environment,
    out: &Path,
    folder: &Path,
    name: &str,
) -> Result<Value> {
    let (title, identity) = show(qml, vars, name)?;
    if name == "Files" {
        ready(qml, vars, name, out)?;
        preview(qml, vars, name, folder)?;
    }
    let before = move_to_small(qml, vars, name, identity)?;
    let node = size(qml, vars, name, &title, identity)?;
    let (small, repeated) = repeat(qml, vars, name, &title, &node)?;
    capture(vars, name, out)?;
    let returned = restore(qml, vars, name, identity, (&repeated, &small))?;
    verify_files(name, &before, &returned)?;
    Ok(
        json!({"consumer":name,"before":before,"small":small,"repeat":repeated,"returned":returned,"tree":node}),
    )
}
fn show(qml: &Path, vars: &Environment, name: &str) -> Result<(String, i64)> {
    invoke(qml, vars, "showConsumer", &[name])?;
    wait("consumer visible", || {
        Ok((state(qml, vars, name)?["window"]["visible"] == true).then_some(()))
    })?;
    let title = state(qml, vars, name)?["window"]["title"]
        .as_str()
        .ok_or("Window title missing")?
        .to_owned();
    let initial_node = wait("consumer tree", || window(vars, &title))?;
    let identity = initial_node["id"]
        .as_i64()
        .ok_or("Container identity missing")?;
    wait("first screen fit", || {
        Ok(fit_complete(&state(qml, vars, name)?, 0).then_some(()))
    })?;
    Ok((title, identity))
}
fn ready(qml: &Path, vars: &Environment, name: &str, out: &Path) -> Result<()> {
    let mut last_retry = Instant::now() - Duration::from_secs(3);
    wait("Files ready", || {
        let snapshot = state(qml, vars, name)?;
        save_json(&out.join("files-wait.json"), &snapshot)?;
        if snapshot["ready"] != true
            && snapshot["error"]
                .as_str()
                .is_some_and(|error| !error.is_empty())
            && last_retry.elapsed() > Duration::from_secs(2)
        {
            invoke(qml, vars, "showConsumer", &[name])?;
            last_retry = Instant::now();
        }
        Ok((snapshot["ready"] == true).then_some(()))
    })?;
    Ok(())
}
fn preview(qml: &Path, vars: &Environment, name: &str, folder: &Path) -> Result<()> {
    invoke(qml, vars, "select", &[])?;
    let selected = folder.join("selected.txt").display().to_string();
    wait("Files preview", || {
        let value = state(qml, vars, name)?;
        Ok((value["selection"] == json!([selected])
            && value["previewBusy"] == false
            && value["preview"].as_object().is_some_and(|v| !v.is_empty()))
        .then_some(()))
    })?;
    Ok(())
}
fn move_to_small(qml: &Path, vars: &Environment, name: &str, identity: i64) -> Result<Value> {
    let before = state(qml, vars, name)?;
    let completed = before["window"]["fit"]["completed"]
        .as_i64()
        .ok_or("First fit count")?;
    sway_ipc(
        vars,
        &format!("[con_id={identity}] move container to output HEADLESS-2"),
    )?;
    wait("fit on smaller output", || {
        let value = state(qml, vars, name)?;
        Ok(
            (value["window"]["screen"] == "HEADLESS-2" && fit_complete(&value, completed))
                .then_some(()),
        )
    })?;
    Ok(before)
}
fn size(qml: &Path, vars: &Environment, name: &str, title: &str, identity: i64) -> Result<Value> {
    let small = state(qml, vars, name)?;
    let outcome = &small["window"]["fit"]["result"];
    require(
        small["window"]["fit"]["error"] == "",
        "Small output fit error",
    )?;
    wait("client size acknowledgement", || {
        let value = state(qml, vars, name)?;
        Ok((value["window"]["width"] == outcome["clientWidth"]
            && value["window"]["height"] == outcome["clientHeight"])
            .then_some(()))
    })?;
    let node = window(vars, title)?.ok_or("Consumer vanished")?;
    require(node["id"] == identity, "Container identity changed")?;
    require(
        outcome["outerWidth"].as_f64().is_some_and(|x| x <= 768.0)
            && outcome["outerHeight"]
                .as_f64()
                .is_some_and(|x| x <= if name == "Calendar" { 460.0 } else { 410.0 }),
        "Small output outer fit exceeded bounds",
    )?;
    Ok(node)
}
fn repeat(
    qml: &Path,
    vars: &Environment,
    name: &str,
    title: &str,
    node: &Value,
) -> Result<(Value, Value)> {
    let small = state(qml, vars, name)?;
    let rect = node["rect"].clone();
    let completed = small["window"]["fit"]["completed"]
        .as_i64()
        .ok_or("Small fit count")?;
    invoke(qml, vars, "repeat", &[name])?;
    wait("coalesced repeated fit", || {
        Ok(fit_complete(&state(qml, vars, name)?, completed).then_some(()))
    })?;
    let repeated = state(qml, vars, name)?;
    require(
        repeated["window"]["fit"]["completed"] == completed + 1
            && repeated["window"]["fit"]["result"]["changed"] == false
            && window(vars, title)?.ok_or("Consumer vanished after repeat")?["rect"] == rect,
        "Repeated fit changed stable window",
    )?;
    Ok((small, repeated))
}
fn capture(vars: &Environment, name: &str, out: &Path) -> Result<()> {
    command(
        &resolve("grim", vars)?,
        &[
            "-o",
            "HEADLESS-2",
            "-s",
            "1.25",
            &out.join(format!("{}-small.png", name.to_lowercase()))
                .display()
                .to_string(),
        ],
        vars,
    )?;
    Ok(())
}
fn restore(
    qml: &Path,
    vars: &Environment,
    name: &str,
    identity: i64,
    (repeated, small): (&Value, &Value),
) -> Result<Value> {
    let completed = repeated["window"]["fit"]["completed"]
        .as_i64()
        .ok_or("Repeated fit count")?;
    sway_ipc(
        vars,
        &format!("[con_id={identity}] move container to output HEADLESS-1"),
    )?;
    wait("return to large output", || {
        let value = state(qml, vars, name)?;
        Ok(
            (value["window"]["screen"] == "HEADLESS-1" && fit_complete(&value, completed))
                .then_some(()),
        )
    })?;
    let returned = state(qml, vars, name)?;
    require(
        returned["window"]["fit"]["error"] == ""
            && returned["window"]["fit"]["result"]["changed"] == false,
        "Return fit changed/error",
    )?;
    require(
        returned["window"]["width"] == small["window"]["width"]
            && returned["window"]["height"] == small["window"]["height"],
        "Return dimensions changed",
    )?;
    Ok(returned)
}
fn verify_files(name: &str, before: &Value, returned: &Value) -> Result<()> {
    if name == "Files" {
        require(
            returned["selection"] == before["selection"]
                && returned["previewOpen"] == before["previewOpen"]
                && returned["preview"] == before["preview"],
            "Files selection/preview lost",
        )?;
    }
    Ok(())
}
