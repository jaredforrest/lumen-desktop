use super::*;

pub(super) fn dismiss(ctx: &mut Context, layer_path: &std::path::Path) -> Result<Value> {
    ctx.named(
        "quickshell",
        &[
            "-p",
            &text(layer_path),
            "ipc",
            "call",
            "transferLayer",
            "closeLayer",
        ],
    )?;
    let restored = wait("layer closes and native keyboard focus returns", || {
        let state = layer_status(ctx, layer_path)?;
        let tree = ctx.native("get_tree")?;
        Ok((state["visible"] == false && !focused(&tree).is_empty()).then_some(tree))
    })?;
    Ok(restored)
}

pub(super) fn send_key(
    ctx: &mut Context,
    LayerViews {
        source,
        remaining,
        child,
    }: LayerViews<'_>,
    before_outputs: &Value,
    layer_path: &std::path::Path,
    restored: &Value,
) -> Result<(Value, Vec<Value>, Vec<String>)> {
    let client_start = fs::read_to_string(ctx.opt.output.join("client.log"))?.len();
    ctx.key(&["z"])?;
    let key_receipts = wait("actual native key recipient after layer close", || {
        let receipts = presses(ctx, client_start)?;
        Ok((!receipts.is_empty()).then_some(receipts))
    })?;
    let outputs = visible_outputs(ctx)?;
    let focused_views = focused(restored);
    save(
        &ctx.opt.output.join("layer-close-outcome.json"),
        &json!({"tree":restored,"focusedViews":focused_views,"outputsBefore":before_outputs,"outputsAfter":outputs,
                "keyPresses":key_receipts,"expectedRemaining":remaining,"source":source,"child":child,
                "layer":layer_status(ctx,layer_path)?}),
    )?;
    Ok((outputs, focused_views, key_receipts))
}

pub(super) fn verify_focus(
    remaining: &Value,
    before_outputs: &Value,
    key_receipts: &[String],
    outputs: &Value,
    focused_views: &[Value],
) -> Result<()> {
    ensure(
        focused_views.len() == 1 && focused_views[0]["id"] == *remaining,
        "Closing exclusive layer restored a moved/offscreen family instead of the remaining source view",
    )?;
    ensure(
        *outputs == *before_outputs,
        "Closing exclusive layer activated the transfer destination",
    )?;
    ensure(
        key_receipts
            .iter()
            .all(|line| line.split_whitespace().nth(1) == Some("1")),
        "Post-layer physical key reached transferred family",
    )?;
    Ok(())
}
