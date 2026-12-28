use super::*;
fn volume(ctx: &Context, keyboard: &mut Keyboard, action_path: &Path) -> Result<()> {
    ctx.ipc("open", &["Audio"])?;
    wait("audio window", || active(ctx))?;
    ctx.ipc("focus", &["Private playback device volume"])?;
    focused(ctx, "Private playback device volume")?;
    keyboard.key("Right")?;
    wait("volume write", || {
        Ok((actions(action_path, "audio")?.len() == 1).then_some(()))
    })?;
    need(
        actions(action_path, "audio")?[0]["args"]
            .as_array()
            .is_some_and(|a| {
                a.len() >= 4 && a[0] == "set-volume" && a[1] == "-l" && a[2] == "1" && a[3] == "1"
            }),
        "Volume adapter command wrong",
    )?;
    Ok(())
}
pub(super) fn audio(
    ctx: &Context,
    keyboard: &mut Keyboard,
    action_path: &Path,
    cases: &mut Vec<Value>,
) -> Result<()> {
    volume(ctx, keyboard, action_path)?;
    keyboard.key("Tab")?;
    focused(ctx, "Mute Private playback device")?;
    keyboard.key("space")?;
    wait("mute write", || {
        Ok((actions(action_path, "audio")?.len() == 2).then_some(()))
    })?;
    need(
        actions(action_path, "audio")?[1]["args"] == json!(["set-mute", "1", "1"]),
        "Mute adapter command wrong",
    )?;
    cases.push(json!({"kind":"Audio","state":state(ctx)?,"writes":actions(action_path,"audio")?}));
    Ok(())
}
pub(super) fn date(ctx: &Context, keyboard: &mut Keyboard, cases: &mut Vec<Value>) -> Result<()> {
    ctx.ipc("open", &["Date"])?;
    wait("date window", || active(ctx))?;
    ctx.ipc("focus", &["Starts year"])?;
    focused(ctx, "Starts year")?;
    keyboard.key("Up")?;
    wait("date numeric step", || {
        Ok((state(ctx)?["date"]
            .as_str()
            .is_some_and(|s| s.starts_with("2027-")))
        .then_some(()))
    })?;
    cases.push(json!({"kind":"Date","state":state(ctx)?}));
    keyboard.key("Escape")?;
    wait("date dismissal", || {
        Ok((state(ctx)?["visible"] == false).then_some(()))
    })?;
    Ok(())
}
fn focus_case(
    ctx: &Context,
    label: &str,
    focus: &str,
    expected: Option<&str>,
    child: bool,
) -> Result<()> {
    ctx.ipc("returnCase", &[label])?;
    wait("return window", || active(ctx))?;
    ctx.ipc(if child { "focusChild" } else { "focus" }, &[focus])?;
    focused(ctx, focus)?;
    let row = state(ctx)?;
    if let Some(recipient) = expected {
        need(
            row["focusAncestry"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == recipient)),
            format!("Return ancestry {label}: {row}"),
        )?;
    }
    Ok(())
}
fn press(
    ctx: &Context,
    keyboard: &mut Keyboard,
    label: &str,
    expected: Option<&str>,
) -> Result<()> {
    keyboard.key("Return")?;
    if let Some(recipient) = expected {
        wait("return action", || {
            Ok((state(ctx)?["returnActions"]
                .as_array()
                .is_some_and(|a| !a.is_empty()))
            .then_some(()))
        })?;
        need(
            state(ctx)?["returnActions"] == json!([recipient]),
            format!("Wrong Return action {label}"),
        )?;
    } else {
        keyboard.text("z")?;
        wait("return input", || {
            Ok((state(ctx)?["input"] == "z").then_some(()))
        })?;
        need(
            state(ctx)?["returnActions"] == json!([]),
            format!("Unwanted Return action {label}: {}", state(ctx)?),
        )?;
    }
    Ok(())
}
pub(super) fn return_cases(
    ctx: &Context,
    keyboard: &mut Keyboard,
    cases: &mut Vec<Value>,
) -> Result<()> {
    for (label, focus, expected, child) in [
        ("input", "Default input", None, false),
        ("cancel", "Cancel", Some("cancel"), false),
        ("cancel-child", "Cancel", Some("cancel"), true),
        ("other", "Other", Some("other"), false),
        ("primary", "Proceed", Some("primary"), false),
        ("primary-child", "Proceed", Some("primary"), true),
        ("disabled", "Default input", None, false),
        ("hidden", "Default input", None, false),
    ] {
        focus_case(ctx, label, focus, expected, child)?;
        press(ctx, keyboard, label, expected)?;
        cases.push(json!({"kind":"ReturnSemantics","case":label,"state":state(ctx)?}));
    }
    Ok(())
}
fn open_editor(ctx: &Context, keyboard: &mut Keyboard) -> Result<()> {
    ctx.ipc("open", &["CalendarEditor"])?;
    wait("calendar editor parent", || {
        let row = state(ctx)?;
        Ok((row["active"] == true && row["loaded"] == true && row["busy"] == false).then_some(()))
    })?;
    ctx.ipc("edit", &[])?;
    focused(ctx, "Event title")?;
    ctx.ipc("focus", &["Starts year"])?;
    focused(ctx, "Starts year")?;
    keyboard.key("Up")?;
    ctx.ipc("focus", &["Cancel"])?;
    focused(ctx, "Cancel")?;
    Ok(())
}
pub(super) fn editor(
    ctx: &Context,
    keyboard: &mut Keyboard,
    action_path: &Path,
    pid: u32,
    cases: &mut Vec<Value>,
) -> Result<()> {
    open_editor(ctx, keyboard)?;
    let row = state(ctx)?;
    bounded(&row, &row["target"])?;
    let painted = paint(
        ctx,
        pid,
        "Calendar",
        &json!({"rect":row["targetText"]["rect"],"color":row["targetText"]["color"]}),
        "editor",
    )?;
    keyboard.key("Return")?;
    wait("Calendar Cancel", || {
        Ok((state(ctx)?["editing"] == false).then_some(()))
    })?;
    need(
        actions(action_path, "calendar")?.iter().all(|row| {
            !matches!(
                row["request"]["action"].as_str(),
                Some("create" | "update" | "delete")
            )
        }),
        "Calendar Cancel attempted mutation",
    )?;
    cases.push(json!({"kind":"CalendarEditor","state":state(ctx)?,"painted":painted}));
    keyboard.key("Escape")?;
    Ok(())
}
