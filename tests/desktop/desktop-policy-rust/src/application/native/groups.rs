use super::*;
pub(super) fn start(ctx: &mut Context) -> Result<(Value, Value, Value)> {
    let grouped = ctx.foot("membership-grouped", "grouped")?;
    let grouped_peer = ctx.foot("membership-grouped", "grouped-peer")?;
    let groups = ctx.tree()?["window_groups"].clone();
    ctx.checked(&format!("lumen_window groups {} on", groups["revision"]))?;
    let before_groups = wait("grouped member", || {
        let groups = ctx.tree()?["window_groups"].clone();
        Ok(groups["groups"]
            .as_array()
            .is_some_and(|rows| includes(rows, &grouped))
            .then_some(groups))
    })?;
    Ok((grouped, grouped_peer, before_groups))
}
pub(super) fn hidden(ctx: &mut Context, grouped: &Value, grouped_peer: &Value) -> Result<()> {
    wait("one hidden group member and one selected peer", || {
        let first_hidden = native_id(ctx, &grouped["id"])?["lumen_state"]["group_hidden"].clone();
        let peer_hidden =
            native_id(ctx, &grouped_peer["id"])?["lumen_state"]["group_hidden"].clone();
        Ok(
            (first_hidden.is_boolean() && peer_hidden.is_boolean() && first_hidden != peer_hidden)
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn project(
    ctx: &mut Context,
    grouped: &Value,
    grouped_peer: &Value,
) -> Result<(Value, Value, Value)> {
    let grouped_before = placement(ctx, grouped)?;
    let peer_before = placement(ctx, grouped_peer)?;
    let masks_before = json!([
        native_id(ctx, &grouped["id"])?["lumen_state"],
        native_id(ctx, &grouped_peer["id"])?["lumen_state"]
    ]);
    assign(ctx, grouped, "all", None)?;
    await_projection(ctx, grouped, Projection::ACTIVE)?;
    await_projection(ctx, grouped_peer, Projection::ACTIVE)?;
    Ok((grouped_before, peer_before, masks_before))
}
pub(super) fn placement_check(
    ctx: &mut Context,
    grouped: &Value,
    grouped_peer: &Value,
    before_groups: Value,
    (grouped_before, peer_before): (Value, Value),
) -> Result<()> {
    need(
        ctx.tree()?["window_groups"] == before_groups,
        "Assignment changed native group presentation or membership",
    )?;
    need(
        placement(ctx, grouped)? == grouped_before,
        "Group assignment rewrote member placement",
    )?;
    need(
        placement(ctx, grouped_peer)? == peer_before,
        "Group assignment rewrote peer placement",
    )?;
    Ok(())
}
pub(super) fn masks(
    ctx: &mut Context,
    grouped: &Value,
    grouped_peer: Value,
    masks_before: Value,
) -> Result<()> {
    need(
        json!([
            native_id(ctx, &grouped["id"])?["lumen_state"],
            native_id(ctx, &grouped_peer["id"])?["lumen_state"]
        ]) == masks_before,
        "Native projection changed independent group visibility masks",
    )?;
    Ok(())
}
pub(super) fn disable(ctx: &mut Context, grouped: &Value) -> Result<()> {
    let native_grouped = native_id(ctx, &grouped["id"])?;
    save(&ctx.opt.output.join("grouped-native.json"), &native_grouped)?;
    let groups = ctx.tree()?["window_groups"].clone();
    ctx.checked(&format!("lumen_window groups {} off", groups["revision"]))?;
    await_projection(ctx, grouped, Projection::ACTIVE)?;
    Ok(())
}
