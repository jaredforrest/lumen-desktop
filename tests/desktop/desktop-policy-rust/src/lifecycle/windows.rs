use super::*;
pub(super) fn launch(ctx: &mut Context) -> Result<(Value, Value, Value, [i64; 3])> {
    ctx.launch(
        "foot",
        &["--app-id=desktop-visible", "sleep", "180"],
        "visible.log",
        false,
    )?;
    let first = wait("visible native window", || ctx.native("desktop-visible"))?;
    let visible_pid = number(&first["pid"])?;
    ctx.launch(
        "foot",
        &["--app-id=desktop-minimized", "sleep", "180"],
        "minimized.log",
        false,
    )?;
    let mini = wait("minimized native window", || {
        ctx.native("desktop-minimized")
    })?;
    let mini_pid = number(&mini["pid"])?;
    ctx.launch(
        "foot",
        &["--app-id=desktop-hidden", "sleep", "180"],
        "hidden.log",
        false,
    )?;
    let hidden = wait("hidden native window", || ctx.native("desktop-hidden"))?;
    let hidden_pid = number(&hidden["pid"])?;
    ctx.checked(&format!("[con_id={}] lumen_window minimize", mini["id"]))?;
    ctx.checked(&format!("[con_id={}] lumen_window hide", hidden["id"]))?;
    Ok((first, mini, hidden, [visible_pid, mini_pid, hidden_pid]))
}
pub(super) fn create(ctx: &mut Context) -> Result<(Value, Value, Value)> {
    let source = logical(ctx, "1")?;
    let output = source["outputId"].clone();
    let focused = focused_workspace(ctx)?["name"].clone();
    let created = ctx.mutate("desktop-create", json!({"outputId":output}))?["created"].clone();
    need(
        created["id"].is_null()
            && !workspace_names(ctx)?
                .contains(created["name"].as_str().ok_or("Created name missing")?),
        "Created desktop unexpectedly native",
    )?;
    need(
        focused_workspace(ctx)?["name"] == focused,
        "Creating desktop changed focus",
    )?;
    need(
        logical(ctx, created["name"].as_str().ok_or("Created name")?)?["logicalId"]
            == created["logicalId"],
        "Created desktop missing from fresh backend",
    )?;
    let _ = ctx.status()?;
    Ok((source, output, created))
}
pub(super) fn remove(
    ctx: &mut Context,
    source: &Value,
    created: &Value,
    before: &BTreeMap<&str, Value>,
) -> Result<()> {
    ctx.mutate(
        "desktop-remove",
        json!({"source":source["logicalId"],"destination":created["logicalId"]}),
    )?;
    need(
        !ctx.status()?["workspaces"]
            .as_array()
            .ok_or("Missing workspaces")?
            .iter()
            .any(|item| item["logicalId"] == source["logicalId"]),
        "Removed desktop retained",
    )?;
    for (name, id) in before {
        need(
            native(ctx, name)?["id"] == *id,
            format!("{name} identity changed"),
        )?;
    }
    Ok(())
}
pub(super) fn verify(
    ctx: &Context,
    created: &Value,
    [visible_pid, mini_pid, hidden_pid]: [i64; 3],
) -> Result<()> {
    need(
        native(ctx, "desktop-minimized")?["lumen_state"]["minimised"] == true
            && native(ctx, "desktop-hidden")?["lumen_state"]["hidden"] == true,
        "Saved hidden/minimized state changed",
    )?;
    need(
        native(ctx, "desktop-minimized")?["lumen_state"]["restore_workspace"] == created["name"]
            && native(ctx, "desktop-hidden")?["lumen_state"]["restore_workspace"]
                == created["name"],
        "Restore workspace not updated",
    )?;
    for pid in [visible_pid, mini_pid, hidden_pid] {
        need(
            unsafe { libc::kill(pid as i32, 0) } == 0,
            "Native window process died",
        )?;
    }
    Ok(())
}
pub(super) fn restore(
    ctx: &mut Context,
    mini: &Value,
    hidden: &Value,
    created: &Value,
    before: &BTreeMap<&str, Value>,
) -> Result<()> {
    ctx.checked(&format!("[con_id={}] scratchpad show", mini["id"]))?;
    ctx.checked(&format!("[con_id={}] lumen_window unhide", hidden["id"]))?;
    wait("restored windows on destination", || {
        Ok(ctx.status()?["windows"]
            .as_array()
            .is_some_and(|rows| {
                rows.iter()
                    .filter(|row| before.values().any(|id| *id == row["id"]))
                    .all(|row| row["workspace"] == created["name"])
            })
            .then_some(()))
    })?;
    Ok(())
}
