use super::*;
fn fixed_commands(ctx: &mut Context, id: &Value, original: &Value) -> Result<()> {
    click(ctx, id, 2)?;
    ctx.key(&["-k", "Escape"])?;
    let after = native(ctx, id)?.ok_or("Fixed client disappeared")?;
    need(
        after["rect"] == *original && after["fullscreen_mode"].as_i64().unwrap_or(0) == 0,
        "Disabled fixed-size green control changed geometry",
    )?;
    ctx.picture("fixed-disabled.png")?;
    for action in [
        "fullscreen",
        "fill",
        "zoom",
        "left",
        "right",
        "top",
        "bottom",
        "top-left",
        "top-right",
        "bottom-left",
        "bottom-right",
    ] {
        rejected(ctx, id, action)?;
        let after = native(ctx, id)?.ok_or("Fixed client disappeared")?;
        need(
            after["rect"] == *original && after["fullscreen_mode"].as_i64().unwrap_or(0) == 0,
            format!("Unavailable {action} changed fixed-size client"),
        )?;
    }
    Ok(())
}
fn minimize(ctx: &mut Context, id: &Value, original: &Value) -> Result<()> {
    click(ctx, id, 1)?;
    wait("fixed-size native minimize", || {
        Ok(native(ctx, id)?.filter(|node| node["lumen_state"]["minimised"] == true))
    })?;
    ctx.checked(&format!("[con_id={id}] scratchpad show"))?;
    wait("fixed-size native restore", || {
        Ok(native(ctx, id)?.filter(|node| node["lumen_state"]["minimised"] == false))
    })?;
    need(
        native(ctx, id)?.ok_or("Fixed client vanished")?["rect"] == *original,
        "Fixed-size minimize changed geometry",
    )?;
    Ok(())
}
pub(super) fn fixed(ctx: &mut Context) -> Result<()> {
    let client = path(ctx.opt.client.as_ref().ok_or("Missing constraint client")?);
    let fixed_index = ctx.launch(&client, &["fixed"], "fixed.log", true)?;
    let fixed = wait("fixed-size constrained client", || {
        named(ctx, "Constraint fixture")
    })?;
    let id = &fixed["id"];
    let original = settled(ctx, id)?["rect"].clone();
    fixed_commands(ctx, id, &original)?;
    minimize(ctx, id, &original)?;
    ctx.write(fixed_index, "q\n")?;
    ctx.children[fixed_index].stop(libc::SIGTERM)?;
    wait("retired fixed client", || {
        Ok(native(ctx, id)?.is_none().then_some(()))
    })?;
    Ok(())
}
fn refuse(ctx: &mut Context, utility_id: &Value, utility_rect: &Value) -> Result<()> {
    for index in [1, 2] {
        click(ctx, utility_id, index)?;
        ctx.key(&["-k", "Escape"])?;
        let row = native(ctx, utility_id)?.ok_or("Utility disappeared")?;
        need(
            row["rect"] == *utility_rect
                && row["fullscreen_mode"].as_i64().unwrap_or(0) == 0
                && row["lumen_state"]["minimised"] == false,
            "Unavailable utility control mutated window",
        )?;
    }
    for action in ["minimize", "fullscreen"] {
        rejected(ctx, utility_id, action)?;
        let row = native(ctx, utility_id)?.ok_or("Utility disappeared")?;
        need(
            row["rect"] == *utility_rect && row["lumen_state"]["minimised"] == false,
            "Unavailable utility action changed window",
        )?;
    }
    Ok(())
}
pub(super) fn utility(ctx: &mut Context) -> Result<()> {
    let (_, utility) = open(ctx, "Quick Look")?;
    let utility_id = &utility["id"];
    let utility_rect = settled(ctx, utility_id)?["rect"].clone();
    refuse(ctx, utility_id, &utility_rect)?;
    ctx.picture("utility-disabled.png")?;
    click(ctx, utility_id, 0)?;
    wait("utility close", || {
        Ok(native(ctx, utility_id)?.is_none().then_some(()))
    })?;
    Ok(())
}
