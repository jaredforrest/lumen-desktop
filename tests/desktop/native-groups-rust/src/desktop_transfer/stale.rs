use super::*;

pub(super) fn malformed(ctx: &mut Context, id: &Value) -> Result<(Value, Vec<u8>)> {
    let (_, source, _, wire) = capture(ctx, id, "1")?;
    for (label, bad) in [
        ("truncated", wire[..wire.len() - 1].to_vec()),
        ("trailing", {
            let mut b = wire.clone();
            b.push(0);
            b
        }),
        ("unknown-version", {
            let mut b = wire.clone();
            b[3] = b'9';
            b
        }),
        ("obsolete-transfer-version", {
            let mut b = wire.clone();
            b[3] = b'1';
            b
        }),
        ("invalid-utf8", {
            let mut b = wire.clone();
            let last = b.len() - 1;
            b[last] = 0xff;
            b
        }),
        ("nul-name", {
            let mut b = wire.clone();
            let last = b.len() - 1;
            b[last] = 0;
            b
        }),
        ("oversized", vec![1; 2049]),
        ("unsafe-js-id", {
            let mut b = wire.clone();
            b[60..68].copy_from_slice(&9_007_199_254_740_992_u64.to_be_bytes());
            b
        }),
    ] {
        command(ctx, &bad, false, label)?;
    }
    Ok((source, wire))
}

pub(super) fn absent(ctx: &mut Context, id: &Value) -> Result<Vec<u8>> {
    let (_, _, _, absent) = capture(ctx, id, "lumen:fixture-absent-slot")?;
    let mut malformed_absent = absent.clone();
    malformed_absent.push(0);
    command(ctx, &malformed_absent, false, "absent-slot-invalid-wire")?;
    ensure(
        !ctx.native("get_workspaces")?
            .as_array()
            .ok_or("Workspaces")?
            .iter()
            .any(|w| w["name"] == "lumen:fixture-absent-slot"),
        "Refusal left a phantom desktop",
    )?;
    Ok(absent)
}

pub(super) fn recreated(ctx: &mut Context, absent: &[u8]) -> Result<()> {
    let generation = ctx.native("get_tree")?["space_transfer_generation"].clone();
    ctx.sway("workspace lumen:fixture-absent-slot", true)?;
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    wait("native absent slot returned to absence", || {
        Ok((!ctx
            .native("get_workspaces")?
            .as_array()
            .ok_or("Workspaces")?
            .iter()
            .any(|w| w["name"] == "lumen:fixture-absent-slot"))
        .then_some(()))
    })?;
    ensure(
        ctx.native("get_tree")?["space_transfer_generation"] != generation,
        "Native create/destroy serial did not advance",
    )?;
    command(ctx, absent, false, "absent-slot-create-destroy-aba")?;
    Ok(())
}

pub(super) fn resize(
    ctx: &mut Context,
    id: &Value,
    source: &Value,
    wire: &[u8],
) -> Result<(i64, i64)> {
    let old_width = source["rect"][2].as_i64().ok_or("Captured width")?;
    let old_height = source["rect"][3].as_i64().ok_or("Captured height")?;
    ctx.sway(
        &format!(
            "[con_id={id}] resize set width {} px height {} px",
            old_width + 80,
            old_height + 40
        ),
        true,
    )?;
    wait("actual source geometry changed", || {
        Ok((native_window(ctx, 1)?["rect"]["width"] != source["rect"][2]).then_some(()))
    })?;
    command(ctx, wire, false, "source-resized")?;
    ctx.sway(
        &format!("[con_id={id}] resize set width {old_width} px height {old_height} px"),
        true,
    )?;
    Ok((old_width, old_height))
}
