use super::*;

pub(super) fn enable(ctx: &mut Context, id: &Value) -> Result<(Value, Value, Vec<u8>, Value)> {
    let (_, source, dest, wire) = capture(ctx, id, "1")?;
    ctx.group_action("on")?;
    command(ctx, &wire, false, "group-membership-stale-packet")?;
    let source_group = ctx.group(1)?["id"].clone();
    ctx.group_action(&format!(
        "add {source_group} {} {}",
        ctx.captured[3]["id"], ctx.captured[3]["pid"]
    ))?;
    ctx.group_action(&format!("select {source_group}"))?;
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    wait(
        "selected grouped source visible before captured move",
        || Ok((native_window(ctx, 1)?["lumen_state"]["group_hidden"] == false).then_some(())),
    )?;
    Ok((source, dest, wire, source_group))
}

pub(super) fn move_group(
    ctx: &mut Context,
    id: &Value,
    source_group: &Value,
) -> Result<(Value, Value)> {
    let peer_before = frame(ctx, &ctx.captured[3]["id"])?;
    let source_before = frame(ctx, id)?;
    let (_, _, _, grouped_wire) = capture(ctx, id, "1")?;
    command(ctx, &grouped_wire, true, "visible-grouped-root-positive")?;
    wait("moved root receives destination group", || {
        Ok(
            (location(ctx, id)?["name"] == "1" && ctx.group(1)?["id"] != *source_group)
                .then_some(()),
        )
    })?;
    Ok((peer_before, source_before))
}

pub(super) fn verify(
    ctx: &mut Context,
    id: &Value,
    source_group: &Value,
    peer_before: &Value,
    source_before: &Value,
) -> Result<()> {
    let source_after = frame(ctx, id)?;
    let peer_after = frame(ctx, &ctx.captured[3]["id"])?;
    ensure(
        *peer_before == peer_after
            && ctx.group(3)?["id"] == *source_group
            && source_before["rect"] == source_after["rect"]
            && source_before["foreign"] == source_after["foreign"]
            && source_before["pid"] == source_after["pid"]
            && owner(ctx)?["focused"] == true,
        "Grouped transfer changed partner/frame/identity or Overview focus",
    )?;
    save(
        &ctx.opt.output.join("grouped-root-transfer.json"),
        &json!({"sourceBefore":source_before,"sourceAfter":source_after,"peerBefore":peer_before,"peerAfter":peer_after,
                "oldGroup":source_group,"newGroup":ctx.group(1)?}),
    )?;
    Ok(())
}

pub(super) fn reject_hidden(
    ctx: &mut Context,
    id: &Value,
    source: &Value,
    dest: &Value,
) -> Result<()> {
    ensure(
        native_window(ctx, 1)?["lumen_state"]["group_hidden"] == true,
        "Destination's existing selected group was replaced by transferred group",
    )?;
    let mut hidden_source = source.clone();
    hidden_source["workspace"] = location(ctx, id)?["workspace"].clone();
    let hidden_tree = ctx.native("get_tree")?;
    ensure(
        transfer::source(&hidden_tree, id).is_err(),
        "Hidden grouped source offered transfer",
    )?;
    let mut return_destination = dest.clone();
    return_destination["name"] = json!("2");
    return_destination["workspace"] = source["workspace"].clone();
    apply_role_refusal(
        ctx,
        &hidden_source,
        &return_destination,
        "group-hidden-fresh-digest",
    )?;
    Ok(())
}

pub(super) fn minimize(ctx: &mut Context, id: &Value, wire: &[u8]) -> Result<()> {
    ctx.group_action("off")?;
    ctx.sway(
        &format!("[con_id={id}] move container to workspace 2"),
        true,
    )?;
    ctx.sway(&format!("[con_id={id}] lumen_window minimize"), true)?;
    command(ctx, wire, false, "minimized-source")?;
    ctx.sway(&format!("[con_id={id}] scratchpad show"), true)?;
    wait("minimized source restored", || {
        Ok((native_window(ctx, 1)?["lumen_state"]["minimised"] == false
            && location(ctx, id)?["name"] == "2")
            .then_some(()))
    })?;
    Ok(())
}
