use super::*;
pub(super) fn window(args: &Args) -> Result<()> {
    let session = setup(args)?;
    let mut checks = Vec::new();
    for (scale, factor) in [("1", 1.0_f64), ("1.25", 1.25), ("2", 2.0)] {
        session.call(
            "swaymsg",
            &[&format!(
                "output HEADLESS-1 resolution {}x{} scale {scale}",
                (1280.0 * factor) as i32,
                (900.0 * factor) as i32
            )],
        )?;
        for dark in [false, true] {
            capture_views(&session, scale, dark, &mut checks)?;
            test_navigation(&session)?;
        }
    }
    check_log(&session, true)?;
    fs::write(
        session.output.join("result.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"checks":checks}))?,
    )?;
    println!("{}", session.output.join("result.json").display());
    Ok(())
}

fn capture_views(
    session: &Session,
    scale: &str,
    dark: bool,
    checks: &mut Vec<Value>,
) -> Result<()> {
    appearance(session, dark)?;
    for view in ["Month", "Week", "Day", "Year"] {
        session.ipc("view", &[view])?;
        session.wait("calendar view", || {
            session.state().ok().is_some_and(|s| s["view"] == view)
        })?;
        thread::sleep(Duration::from_millis(500));
        let name = format!("{scale}-{}-{view}", if dark { "dark" } else { "light" });
        session.screenshot(&name)?;
        checks.push(json!({"name":name,"state":session.state()?}));
    }
    Ok(())
}
fn test_navigation(session: &Session) -> Result<()> {
    session.ipc("view", &["Month"])?;
    session.ipc("step", &["1"])?;
    session.wait("next month", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["month"] == "2026-11-01")
    })?;
    session.ipc("step", &["-1"])?;
    session.wait("previous month", || {
        session
            .state()
            .ok()
            .is_some_and(|s| s["month"] == "2026-10-01")
    })?;
    session.ipc("edit", &[])?;
    session.wait("calendar edit", || {
        session.state().ok().is_some_and(|s| s["editing"] == true)
    })?;
    session.ipc("closeEditor", &[])?;
    Ok(())
}
