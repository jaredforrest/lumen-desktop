use super::*;
pub(super) fn pair(ctx: &mut Context, qml: &Path) -> Result<([Value; 2], [Value; 2])> {
    ctx.checked("focus output HEADLESS-1")?;
    let first = make(ctx, "first")?;
    length(ctx, qml, "minimized", 1)?;
    dock_call(ctx, qml, "observeFirst", &[])?;
    ctx.checked("focus output HEADLESS-2")?;
    let second = make(ctx, "second")?;
    length(ctx, qml, "minimized", 2)?;
    let ids = [first["id"].clone(), second["id"].clone()];
    let boxes = [first["rect"].clone(), second["rect"].clone()];
    for id in &ids {
        ctx.checked(&format!("[con_id={id}] lumen_window minimize"))?;
    }
    wait("two independent minimized windows", || {
        let row = ui(ctx, qml)?;
        Ok((row["minimized"]
            .as_array()
            .is_some_and(|items| items.len() == 2 && items.iter().all(|item| item == true)))
        .then_some(row))
    })?;
    need(
        ui(ctx, qml)?["keys"] == json!(["synthetic-documents"]),
        "Default application destination did not keep one item",
    )?;
    Ok((ids, boxes))
}
pub(super) fn cycle(ctx: &mut Context, qml: &Path) -> Result<(String, String)> {
    dock_call(ctx, qml, "mode", &["windows"])?;
    let row = length(ctx, qml, "entries", 2)?;
    let mut key1 = dock_call(ctx, qml, "firstKey", &[])?;
    let mut key2 = other_key(&row, &key1)?;
    need(
        !key1.is_empty() && key1 != key2,
        "Same-title minimized windows collided",
    )?;
    dock_call(ctx, qml, "capture", &[&key1])?;
    dock_call(ctx, qml, "cycleMode", &[])?;
    need(
        dock_call(ctx, qml, "stale", &[])? == "false",
        "Same-turn mode cycle resurrected lease",
    )?;
    key1 = dock_call(ctx, qml, "capturedKey", &[])?;
    key2 = other_key(&ui(ctx, qml)?, &key1)?;
    dock_call(ctx, qml, "capture", &[&key2])?;
    Ok((key1, key2))
}
pub(super) fn select(ctx: &mut Context, qml: &Path, key2: &str) -> Result<()> {
    dock_call(ctx, qml, "focus", &[])?;
    wait("Dock keyboard mode", || {
        Ok(ui(ctx, qml)
            .ok()
            .filter(|row| row["keyboard"] == true && row["active"] == true))
    })?;
    let keys = ui(ctx, qml)?["keys"]
        .as_array()
        .ok_or("No Dock keys")?
        .clone();
    let index = keys
        .iter()
        .position(|item| item == key2)
        .ok_or("Second handle absent")?;
    ctx.key(&["-k", "Home"])?;
    for _ in 0..index {
        ctx.key(&["-k", "Right"])?;
    }
    wait("second captured keyboard handle", || {
        Ok((ui(ctx, qml)?["keyboardIndex"] == index as i64).then_some(()))
    })?;
    ctx.key(&["-k", "Return"])?;
    Ok(())
}
pub(super) fn keyboard(
    ctx: &mut Context,
    qml: &Path,
    ids: &[Value; 2],
    boxes: &[Value; 2],
    (key1, old_key2): (&str, String),
) -> Result<String> {
    let restored = minimized(ctx, &ids[1], false)?;
    need(
        restored["focused"] == true
            && restored["rect"] == boxes[1]
            && restored["visible"] == true
            && minimized(ctx, &ids[0], true).is_ok(),
        "Keyboard restored wrong same-title document",
    )?;
    ctx.checked(&format!("[con_id={}] lumen_window minimize", ids[1]))?;
    let row = length(ctx, qml, "entries", 2)?;
    let key2 = other_key(&row, key1)?;
    need(
        key2 != old_key2 && dock_call(ctx, qml, "stale", &[])? == "false",
        "Restore/reminimize reused old action lease",
    )?;
    Ok(key2)
}
pub(super) fn pointer(
    ctx: &mut Context,
    qml: &Path,
    ids: &[Value; 2],
    boxes: &[Value; 2],
    (key1, key2): (&str, &str),
) -> Result<String> {
    point(ctx, qml, key1)?;
    ctx.press()?;
    ctx.release()?;
    let restored = minimized(ctx, &ids[0], false)?;
    need(
        restored["focused"] == true
            && restored["rect"] == boxes[0]
            && restored["visible"] == true
            && minimized(ctx, &ids[1], true).is_ok(),
        "Pointer restored wrong same-title document",
    )?;
    ctx.checked(&format!("[con_id={}] lumen_window minimize", ids[0]))?;
    let row = length(ctx, qml, "entries", 2)?;
    let key1 = other_key(&row, key2)?;
    Ok(key1)
}
