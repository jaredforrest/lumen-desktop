use super::*;
pub(super) fn minimize(
    ctx: &mut Context,
    before: &BTreeMap<&str, Value>,
    created: &Value,
    output: &Value,
) -> Result<Value> {
    for id in before.values() {
        ctx.checked(&format!("[con_id={id}] lumen_window minimize"))?;
    }
    ctx.checked("focus output HEADLESS-2")?;
    let dormant = ctx.mutate("desktop-create", json!({"outputId":output}))?["created"].clone();
    ctx.mutate(
        "desktop-remove",
        json!({"source":created["logicalId"],"destination":dormant["logicalId"]}),
    )?;
    need(
        focused_workspace(ctx)?["output"] == "HEADLESS-2",
        "Removal changed other display focus",
    )?;
    ctx.checked(
        "focus output HEADLESS-1; workspace \"dormant-test-away\"; focus output HEADLESS-2",
    )?;
    need(
        !workspace_names(ctx)?.contains(dormant["name"].as_str().ok_or("Dormant name")?),
        "Dormant desktop materialized too soon",
    )?;
    Ok(dormant)
}
pub(super) fn dormant(
    ctx: &mut Context,
    first: &Value,
    mini: &Value,
    hidden: &Value,
    dormant: &Value,
) -> Result<()> {
    ctx.checked(&format!("[con_id={}] scratchpad show", mini["id"]))?;
    wait("dormant desktop restore", || {
        Ok(ctx.status()?["windows"]
            .as_array()
            .is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["id"] == mini["id"]
                        && row["workspace"] == dormant["name"]
                        && row["output"] == "HEADLESS-1"
                })
            })
            .then_some(()))
    })?;
    for id in [&first["id"], &hidden["id"]] {
        ctx.checked(&format!("[con_id={id}] scratchpad show"))?;
    }
    Ok(())
}
pub(super) fn reverse(ctx: &mut Context, output: &Value) -> Result<()> {
    let _second = ctx.mutate("desktop-create", json!({"outputId":output}))?["created"].clone();
    let _third = ctx.mutate("desktop-create", json!({"outputId":output}))?["created"].clone();
    let current = order(ctx, &output)?;
    let reversed: Vec<Value> = current.iter().rev().cloned().collect();
    ctx.mutate(
        "desktop-reorder",
        json!({"outputId":output,"order":reversed}),
    )?;
    need(
        ctx.status()?["auto_reorder"] == false && order(ctx, &output)? == reversed,
        "Manual order not preserved",
    )?;
    Ok(())
}
pub(super) fn disconnect(ctx: &mut Context) -> Result<()> {
    let output_b = ctx.status()?["outputs"]
        .as_array()
        .ok_or("Missing outputs")?
        .iter()
        .find(|v| v["name"] == "HEADLESS-2")
        .ok_or("Second output missing")?["logicalId"]
        .clone();
    let remote = ctx.mutate("desktop-create", json!({"outputId":output_b}))?["created"].clone();
    ctx.checked("output HEADLESS-2 disable")?;
    wait("remote desktop evacuation", || {
        Ok(
            (logical(ctx, remote["name"].as_str().ok_or("Remote name")?)?["output"]
                == "HEADLESS-1")
                .then_some(()),
        )
    })?;
    need(
        logical(ctx, remote["name"].as_str().ok_or("Remote name")?)?["available"] == true,
        "Remote desktop not reachable",
    )?;
    Ok(())
}
