use super::*;
pub(super) fn card(args: &Args) -> Result<()> {
    let session = setup(args)?;
    let mut checks = Vec::new();
    for (scale, factor) in [("1", 1.0_f64), ("1.25", 1.25), ("2", 2.0)] {
        for height in [900, 600, 450] {
            session.call(
                "swaymsg",
                &[&format!(
                    "output HEADLESS-1 resolution {}x{} scale {scale}",
                    (1280.0 * factor) as i32,
                    (f64::from(height) * factor) as i32
                )],
            )?;
            thread::sleep(Duration::from_millis(500));
            for dark in [false, true] {
                let state = edit(&session, dark)?;
                validate_bounds(&state)?;
                let name = format!("{scale}-{height}-{}", if dark { "dark" } else { "light" });
                session.screenshot(&name)?;
                checks.push(json!({"name":name,"state":state}));
                cancel(&session)?;
            }
        }
    }
    check_log(&session, false)?;
    fs::write(
        session.output.join("result.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"checks":checks}))?,
    )?;
    println!("{}", session.output.join("result.json").display());
    Ok(())
}

fn edit(session: &Session, dark: bool) -> Result<Value> {
    appearance(session, dark)?;
    session.ipc("edit", &[if dark { "true" } else { "false" }])?;
    thread::sleep(Duration::from_millis(500));
    session.call(
        "wtype",
        &[
            "-s",
            "150",
            "-M",
            "ctrl",
            "-k",
            "a",
            "-m",
            "ctrl",
            "Edited event title",
        ],
    )?;
    session.wait("title edit", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["title"] == "Edited event title")
    })?;
    session.ipc("notes", &[])?;
    session.call(
        "wtype",
        &[
            "-s",
            "150",
            "-M",
            "ctrl",
            "-k",
            "a",
            "-m",
            "ctrl",
            "Retained notes",
        ],
    )?;
    session.wait("notes edit", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["notes"] == "Retained notes")
    })?;
    session.ipc("save", &[])?;
    session.wait("save error", || {
        session.state().ok().is_some_and(|s| {
            s["error"].as_str().is_some_and(|value| !value.is_empty()) && s["busy"] == false
        })
    })?;
    let state = session.state()?;
    if state["editing"] != true
        || state["title"] != "Edited event title"
        || state["notes"] != "Retained notes"
    {
        return Err(format!("editor lost content: {state}").into());
    }
    Ok(state)
}
fn validate_bounds(state: &Value) -> Result<()> {
    for name in ["save", "cancel", "notesBounds"] {
        let bounds = &state[name];
        let y = bounds["y"].as_f64().ok_or("missing control bounds")?;
        let h = bounds["height"].as_f64().ok_or("missing control height")?;
        let panel = state["height"].as_f64().ok_or("missing panel height")?;
        if bounds["visible"] != true || y < 0.0 || y + h > panel {
            return Err(format!("{name} outside panel: {state}").into());
        }
    }
    Ok(())
}

fn cancel(session: &Session) -> Result<()> {
    session.ipc("cancel", &[])?;
    session.wait("cancel edit", || {
        session.state().ok().is_some_and(|s| s["editing"] == false)
    })?;
    Ok(())
}
