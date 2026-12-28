use super::*;
pub(super) fn check_pointer_action(name: &str, after: &Value) -> Result<()> {
    match name {
        "remote" => ensure(after["filter"] == "VNC", "Remote filter click failed"),
        "help" => ensure(after["focused"] == true, "Help focus click failed"),
        "session" => ensure(
            after["visible"] == false && after["records"].as_array().is_some_and(Vec::is_empty),
            "Session cancel failed",
        ),
        _ => {
            let expected = match name {
                "panel" => "panel",
                "calendar" => "calendar:2026-10-20",
                "notification" => "notification:7:default",
                "dock" => "dock:two",
                _ => return Err(fail("Unknown surface")),
            };
            ensure(
                after["records"] == json!([expected]),
                format!("{name} pointer action failed: {after}"),
            )
        }
    }
}
pub(super) fn check_keyboard_action(
    f: &mut Session,
    qml: &Path,
    output_rect: &Value,
    name: &str,
) -> Result<()> {
    match name {
        "help" => {
            f.call("wtype", &["k"])?;
            wait("Help query", 12, || {
                Ok((state(f, qml, output_rect)?["helpQuery"] == "k").then_some(()))
            })?;
        }
        "panel" | "calendar" | "notification" => {
            activate(f, qml, output_rect, name)?;
        }
        "dock" => {
            dock(f, qml, output_rect)?;
        }
        _ => {}
    }
    Ok(())
}
fn activate(f: &mut Session, qml: &Path, output_rect: &Value, name: &str) -> Result<()> {
    if name == "notification" {
        ensure(
            ipc(f, qml, "focusTarget", &[])? == "true",
            "Notification focus failed",
        )?;
    }
    f.call("wtype", &["-k", "space"])?;
    wait("keyboard action", 12, || {
        Ok((state(f, qml, output_rect)?["records"]
            .as_array()
            .map_or(0, Vec::len)
            == 2)
            .then_some(()))
    })?;
    let value = state(f, qml, output_rect)?;
    let rows = value["records"].as_array().ok_or("Records absent")?;
    ensure(
        rows[0] == rows[1],
        format!("{name} pointer and keyboard actions differ"),
    )?;
    Ok(())
}
fn dock(f: &mut Session, qml: &Path, output_rect: &Value) -> Result<()> {
    ipc(f, qml, "focusDock", &[])?;
    wait("Dock keyboard mode", 12, || {
        Ok((state(f, qml, output_rect)?["dock"]["keyboard"] == true).then_some(()))
    })?;
    f.call("wtype", &["-k", "Home", "-k", "Right", "-k", "Return"])?;
    wait("Dock keyboard action", 12, || {
        Ok((state(f, qml, output_rect)?["records"]
            .as_array()
            .map_or(0, Vec::len)
            == 2)
            .then_some(()))
    })?;
    ensure(
        state(f, qml, output_rect)?["records"] == json!(["dock:two", "dock:two"]),
        "Dock keyboard action mismatch",
    )?;
    Ok(())
}
