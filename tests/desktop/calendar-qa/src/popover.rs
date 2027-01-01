use super::*;
pub(super) fn popover(args: &Args) -> Result<()> {
    let mut session = setup(args)?;
    let palettes = read_palettes(args)?;
    let mut checks = Vec::new();
    for theme in ["light", "dark"] {
        let ui = start(&mut session, theme, &palettes)?;
        keyboard_navigation(&session)?;
        checks.push(format!("{theme} real keyboard date navigation"));
        notifications(&session, theme)?;
        capture_matrix(&session, theme, &mut checks)?;
        preferences(&session)?;
        editor(&session, theme)?;
        restart(&mut session, &ui, theme)?;
        checks.push(format!("{theme} saved preferences survive restart"));
        session.stop_last()?;
        check_logs(&session, theme)?;
    }
    fs::write(
        session.output.join("results.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"checks":checks}))?,
    )?;
    println!("PASS calendar/notification regression and capture matrix");
    Ok(())
}

fn start(session: &mut Session, theme: &str, palettes: &Value) -> Result<String> {
    session.call(
        "swaymsg",
        &["output HEADLESS-1 resolution 900x1000 scale 1"],
    )?;
    thread::sleep(Duration::from_millis(200));
    let appearance = session.output.join(format!("{theme}.json"));
    fs::write(
        &appearance,
        serde_json::to_vec(&json!({
            "font":palettes["font"],"palette":palettes[theme],
            "preferences":{"mode":theme,"reduceMotion":true}
        }))?,
    )?;
    session
        .env
        .push(("LUMEN_APPEARANCE_STATE".into(), appearance.into()));
    let ui = session.ui.to_string_lossy().into_owned();
    session.launch("quickshell", &["-p", &ui], theme)?;
    session.wait("calendar events", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["events"] == 8 && s["busy"] == false)
    })?;
    Ok(ui)
}
fn keyboard_navigation(session: &Session) -> Result<()> {
    session.ipc("check", &[])?;
    session.wait("date logic", || {
        session.state().ok().is_some_and(|s| s["busy"] == false)
    })?;
    let mut keyboard = session
        .command("wtype")
        .args(["-s", "500", "-k", "Right"])
        .spawn()?;
    thread::sleep(Duration::from_millis(200));
    session.ipc("focusGrid", &[])?;
    expect(keyboard.wait()?.success(), "Physical calendar key failed")?;
    session.wait("keyboard date navigation", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["selected"] == "2026-10-17")
    })?;
    Ok(())
}
fn notifications(session: &Session, theme: &str) -> Result<()> {
    session.ipc("today", &[])?;
    session.wait("today", || {
        session.state().ok().is_some_and(|s| s["busy"] == false)
    })?;
    session.screenshot(&format!("{theme}-collapsed"))?;
    session.ipc("notificationCheck", &[])?;
    thread::sleep(Duration::from_millis(200));
    session.ipc("notificationOpen", &[])?;
    session.ipc("notificationPolicy", &[])?;
    session.screenshot(&format!("{theme}-panel"))?;
    Ok(())
}
fn capture_matrix(session: &Session, theme: &str, checks: &mut Vec<String>) -> Result<()> {
    for (resolution, scale) in [("1920x1080", "1"), ("1920x1080", "2"), ("1280x720", "2")] {
        session.call(
            "swaymsg",
            &[&format!(
                "output HEADLESS-1 resolution {resolution} scale {scale}"
            )],
        )?;
        thread::sleep(Duration::from_millis(250));
        let state = session.state()?;
        expect(
            state["scale"] == 1
                && state["contentHeight"]
                    .as_f64()
                    .is_some_and(|height| height > 0.)
                && state["width"].as_f64().is_some_and(|width| width <= 344.),
            &format!("Calendar panel clipped at {resolution} scale {scale}: {state}"),
        )?;
        session.screenshot(&format!("{theme}-{resolution}-{scale}"))?;
        checks.push(format!(
            "{theme} readable panel at {resolution} scale {scale}"
        ));
    }
    Ok(())
}
fn preferences(session: &Session) -> Result<()> {
    session.ipc("preferences", &["agenda", "calendar-first", "false"])?;
    session.wait("agenda preference", || {
        session.state().ok().is_some_and(|s| {
            s["calendarVisible"] == false && s["style"] == "agenda" && s["calendarFirst"] == true
        })
    })?;
    let preference = session
        .output
        .join("state/lumen-desktop/session/notification-centre.json");
    session.wait("saved calendar preference", || {
        fs::read(&preference)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|value| value["calendarVisible"] == false)
    })?;
    session.call(
        "swaymsg",
        &["output HEADLESS-1 resolution 900x1000 scale 1"],
    )?;
    thread::sleep(Duration::from_millis(200));
    session.ipc("preferences", &["month", "notifications-first", "true"])?;
    session.wait("month preference", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["calendarVisible"] == true)
    })?;
    Ok(())
}
fn editor(session: &Session, theme: &str) -> Result<()> {
    session.ipc("editWidgets", &[])?;
    session.screenshot(&format!("{theme}-widget-editor"))?;
    session.ipc("editor", &[])?;
    session.wait("event editor", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["editorVisible"] == true)
    })?;
    thread::sleep(Duration::from_millis(500));
    session.ipc("editorCheck", &[])?;
    session.screenshot(&format!("{theme}-event-editor"))?;
    Ok(())
}
fn restart(session: &mut Session, ui: &str, theme: &str) -> Result<()> {
    session.stop_last()?;
    session.launch("quickshell", &["-p", &ui], &format!("{theme}-restart"))?;
    session.wait("saved preferences after restart", || {
        session.state().ok().is_some_and(|s| {
            s["style"] == "month" && s["calendarVisible"] == true && s["calendarFirst"] == false
        })
    })?;
    Ok(())
}

fn check_logs(session: &Session, theme: &str) -> Result<()> {
    for suffix in ["", "-restart"] {
        let log = fs::read_to_string(session.output.join(format!("{theme}{suffix}.log")))?;
        for bad in [
            "Failed to load configuration",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
        ] {
            expect(!log.contains(bad), &format!("Calendar log contains {bad}"))?;
        }
    }
    Ok(())
}

fn read_palettes(args: &Args) -> Result<Value> {
    let palettes: Value = serde_json::from_slice(&fs::read(
        args.assets
            .parent()
            .ok_or("Missing appearance asset parent")?
            .join("appearance/palette.json"),
    )?)?;
    Ok(palettes)
}
