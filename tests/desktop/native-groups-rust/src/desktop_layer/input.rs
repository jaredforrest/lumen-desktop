use super::*;

pub(super) fn prepare(ctx: &mut Context) -> Result<(Value, Value, Value, Value)> {
    if ctx.opt.effects {
        ensure(
            fs::read_to_string(ctx.opt.output.join("sway.log"))?.contains("llvmpipe"),
            "Actual software effects renderer missing",
        )?;
    }
    let registered = ctx.named("lumen-spaces", &["status"])?;
    fs::write(
        ctx.opt.output.join("layer-display-registration.json"),
        registered,
    )?;
    let source = ctx.captured[0]["id"].clone();
    let remaining = ctx.captured[1]["id"].clone();
    let child = ctx.captured[2]["id"].clone();
    ctx.sway(&format!("[con_id={source}] focus"), true)?;
    wait("exact native source focus before layer", || {
        let views = focused(&ctx.native("get_tree")?);
        Ok((views.len() == 1 && views[0]["id"] == source).then_some(()))
    })?;
    let before_outputs = visible_outputs(ctx)?;
    Ok((source, remaining, child, before_outputs))
}

pub(super) fn capture_layer(ctx: &mut Context) -> Result<PathBuf> {
    let layer_path = ctx.root.0.join("transfer-layer.qml");
    fs::write(
        &layer_path,
        include_str!("../../desktop-transfer-layer.qml"),
    )?;
    ctx.launch(
        Path::new("quickshell"),
        &["-p", &text(&layer_path)],
        "transfer-layer.log",
        false,
    )?;
    wait("actual exclusive layer focus", || {
        let state = layer_status(ctx, &layer_path)?;
        Ok((state["active"] == true
            && state["visible"] == true
            && focused(&ctx.native("get_tree")?).is_empty())
        .then_some(()))
    })?;
    layer_key(ctx, &layer_path, "x", "before-transfer")?;
    Ok(layer_path)
}

pub(super) fn transfer_family(
    ctx: &mut Context,
    source: &Value,
    child: &Value,
    layer_path: &std::path::Path,
) -> Result<Vec<Value>> {
    let tree = desktop_transfer::stable(ctx)?;
    let (capture, members) = transfer::source_family(&tree, source)?;
    ensure(
        members.len() == 2 && members.iter().any(|node| node["id"] == *child),
        "Actual root and nonmodal child must form the captured family",
    )?;
    let destination = transfer::destination(
        &tree,
        &json!({"logicalId":"exclusive-layer-target","id":null,"name":"exclusive-layer-target","output":"HEADLESS-1"}),
    )?;
    let snapshot = transfer::snapshot(&tree)?;
    let wire = transfer::packet(&snapshot, &capture, &destination)?;
    save(
        &ctx.opt.output.join("layer-captured-family.json"),
        &json!({"tree":tree,"snapshot":snapshot,"source":capture,"destination":destination,"members":members,
                "layer":layer_status(ctx,layer_path)?}),
    )?;
    desktop_transfer::command(ctx, &wire, true, "exclusive-layer-family")?;
    Ok(members)
}

pub(super) fn wait_transfer(ctx: &mut Context, source: &Value, child: &Value) -> Result<()> {
    wait("actual family reaches inactive target", || {
        Ok(
            (desktop_transfer::location(ctx, source)?["name"] == "exclusive-layer-target"
                && desktop_transfer::location(ctx, child)?["name"] == "exclusive-layer-target")
                .then_some(()),
        )
    })?;
    Ok(())
}

pub(super) fn verify_family(ctx: &mut Context, source: &Value, members: &[Value]) -> Result<Value> {
    let after = desktop_transfer::stable(ctx)?;
    let mut all = Vec::new();
    nodes(&after, &mut all);
    let moved = members
        .iter()
        .map(|before| {
            let now = all
                .iter()
                .find(|node| node["id"] == before["id"])
                .ok_or("Transferred family member missing")?;
            Ok((before, *now))
        })
        .collect::<Result<Vec<_>>>()?;
    for (before, now) in &moved {
        ensure(
            identity(before) == identity(now),
            "Transfer changed exact family identity/role/hide state",
        )?;
        for size in ["width", "height"] {
            ensure(
                before["rect"][size] == now["rect"][size],
                "Family dimensions changed",
            )?;
        }
    }
    let root_before = &members[0];
    let root_after = all
        .iter()
        .find(|node| node["id"] == *source)
        .ok_or("Transferred root missing")?;
    for (before, now) in &moved {
        for axis in ["x", "y"] {
            ensure(
                integer(&before["rect"][axis])? - integer(&root_before["rect"][axis])?
                    == integer(&now["rect"][axis])? - integer(&root_after["rect"][axis])?,
                "Family offset changed",
            )?;
        }
    }
    Ok(after)
}

pub(super) fn verify_layer(
    ctx: &mut Context,
    before_outputs: &Value,
    layer_path: &std::path::Path,
    after: &Value,
) -> Result<()> {
    ensure(
        focused(after).is_empty() && visible_outputs(ctx)? == *before_outputs,
        "Transfer stole exclusive keyboard ownership or changed visible output",
    )?;
    layer_key(ctx, layer_path, "y", "after-transfer")?;
    save(
        &ctx.opt.output.join("layer-still-owns-input.json"),
        &json!({"tree":after,"layer":layer_status(ctx,layer_path)?,"outputs":visible_outputs(ctx)?}),
    )?;
    Ok(())
}
