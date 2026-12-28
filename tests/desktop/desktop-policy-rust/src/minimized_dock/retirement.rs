use super::*;
pub(super) fn retire(ctx: &mut Context, qml: &Path, ids: &[Value; 2], key1: String) -> Result<()> {
    dock_call(ctx, qml, "capture", &[&key1])?;
    point(ctx, qml, &key1)?;
    ctx.press()?;
    wait("captured held Dock key", || {
        Ok((ui(ctx, qml)?["pressed"] == key1).then_some(()))
    })?;
    ctx.checked(&format!("[con_id={}] kill", ids[0]))?;
    wait("retired first native document", || {
        Ok(node(ctx, &ids[0])?.is_none().then_some(()))
    })?;
    Ok(())
}
pub(super) fn replace(ctx: &mut Context, qml: &Path, ids: &[Value; 2]) -> Result<Value> {
    let third = make(ctx, "replacement")?;
    let id3 = third["id"].clone();
    ctx.checked(&format!("[con_id={id3}] lumen_window minimize"))?;
    length(ctx, qml, "entries", 2)?;
    let attempts = ui(ctx, qml)?["attempts"].clone();
    ctx.release()?;
    wait("retired press key cleared", || {
        Ok((ui(ctx, qml)?["pressed"] == "").then_some(()))
    })?;
    need(
        dock_call(ctx, qml, "stale", &[])? == "false"
            && minimized(ctx, &id3, true).is_ok()
            && minimized(ctx, &ids[1], true).is_ok()
            && ui(ctx, qml)?["attempts"] == attempts
            && ui(ctx, qml)?["launches"] == 0,
        "Held retired handle activated replacement or bystander",
    )?;
    Ok(id3)
}
pub(super) fn change(
    ctx: &mut Context,
    qml: &Path,
    ids: &[Value; 2],
    id3: &Value,
    key2: &str,
) -> Result<()> {
    let key3 = other_key(&ui(ctx, qml)?, key2)?;
    point(ctx, qml, &key3)?;
    ctx.press()?;
    wait("held replacement Dock key", || {
        Ok((ui(ctx, qml)?["pressed"] == key3).then_some(()))
    })?;
    dock_call(ctx, qml, "mode", &["application"])?;
    length(ctx, qml, "entries", 0)?;
    ctx.release()?;
    wait("destination change clears held item", || {
        Ok((ui(ctx, qml)?["pressed"] == "").then_some(()))
    })?;
    need(
        minimized(ctx, &ids[1], true).is_ok()
            && minimized(ctx, id3, true).is_ok()
            && ui(ctx, qml)?["launches"] == 0,
        "Destination change launched or restored a window",
    )?;
    Ok(())
}
