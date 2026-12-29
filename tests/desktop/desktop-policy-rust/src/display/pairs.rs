use super::*;
fn secondary(ctx: &mut Context) -> Result<(Value, Value, Value, Value, Value)> {
    ctx.checked(
        "focus output HEADLESS-2; workspace \"pair-source\"; move workspace to output HEADLESS-2",
    )?;
    let pair_a = ctx.foot("display-pair", "pair-a")?;
    let pair_b = ctx.foot("display-pair", "pair-b")?;
    let original_a = ctx.find(&pair_a["id"])?.ok_or("Pair A missing")?["rect"].clone();
    let original_b = ctx.find(&pair_b["id"])?.ok_or("Pair B missing")?["rect"].clone();
    let pair_reply = Command::new(&ctx.swaymsg)
        .args([
            "-r",
            &format!("lumen_pair create {} {}", pair_a["id"], pair_b["id"]),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        pair_reply.status.success(),
        format!(
            "Secondary pair refused before coupling: {}",
            String::from_utf8_lossy(&pair_reply.stdout)
        ),
    )?;
    let pair_id = ctx.find(&pair_a["id"])?.ok_or("Paired A missing")?["lumen_pair"]["id"].clone();
    need(
        !pair_id.is_null(),
        "Secondary pair was not created before coupling",
    )?;
    Ok((pair_a, pair_b, original_a, original_b, pair_id))
}
pub(super) fn coupled(ctx: &mut Context, settings: &Path) -> Result<()> {
    let (pair_a, pair_b, original_a, original_b, pair_id) = secondary(ctx)?;
    configure(
        ctx,
        &settings,
        &json!({"spaces":{"separateDisplays":false,
        "primaryDisplay":{"kind":"connector","name":"HEADLESS-1"}}}),
    )?;
    need(
        ctx.find(&pair_a["id"])?.ok_or("Pair lost")?["lumen_pair"]["id"] == pair_id,
        "Existing secondary pair lost identity during coupling",
    )?;
    ctx.checked(&format!("lumen_pair ratio {} 0.6", pair_a["id"]))?;
    wait_ratio(ctx, &pair_a, &pair_b)?;
    ctx.checked(&format!("lumen_pair leave {}", pair_a["id"]))?;
    wait_survivor(ctx, &pair_a, &pair_b, &original_a)?;
    ctx.checked(&format!("lumen_pair leave {}", pair_b["id"]))?;
    restore(ctx, &pair_a, &pair_b, original_a, original_b)?;
    let rejected = Command::new(&ctx.swaymsg)
        .args([
            "-r",
            &format!("lumen_pair create {} {}", pair_a["id"], pair_b["id"]),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        !rejected.status.success(),
        "New secondary pair was permitted in coupled mode",
    )?;
    Ok(())
}
fn wait_ratio(ctx: &Context, pair_a: &Value, pair_b: &Value) -> Result<()> {
    wait("secondary pair ratio applied to both clients", || {
        let a = ctx.find(&pair_a["id"])?.ok_or("Pair A disappeared")?;
        let b = ctx.find(&pair_b["id"])?.ok_or("Pair B disappeared")?;
        let left = number(&a["rect"]["width"])?;
        let right = number(&b["rect"]["width"])?;
        // A 60:40 split permits one pixel of rounding at the shared edge.
        Ok((right > 0 && (2 * left - 3 * right).abs() <= 5).then_some(()))
    })?;
    Ok(())
}
fn wait_survivor(ctx: &Context, pair_a: &Value, pair_b: &Value, original_a: &Value) -> Result<()> {
    wait("secondary pair survivor", || {
        let a = ctx.find(&pair_a["id"])?.ok_or("Pair A disappeared")?;
        let b = ctx.find(&pair_b["id"])?.ok_or("Pair B disappeared")?;
        Ok((&a["rect"] == original_a && b["lumen_pair"]["survivor"] == true).then_some(()))
    })?;
    Ok(())
}
fn restore(
    ctx: &Context,
    pair_a: &Value,
    pair_b: &Value,
    original_a: Value,
    original_b: Value,
) -> Result<()> {
    wait("secondary pair geometry restoration", || {
        let a = ctx.find(&pair_a["id"])?.ok_or("Pair A disappeared")?;
        let b = ctx.find(&pair_b["id"])?.ok_or("Pair B disappeared")?;
        Ok((a["rect"] == original_a && b["rect"] == original_b).then_some(()))
    })?;
    Ok(())
}
pub(super) fn primary(ctx: &mut Context) -> Result<(Value, Value, Value, Value)> {
    ctx.checked("focus output HEADLESS-1; workspace \"primary-pair-source\"; move workspace to output HEADLESS-1")?;
    let main_a = ctx.foot("display-main-pair", "main-pair-a")?;
    let main_b = ctx.foot("display-main-pair", "main-pair-b")?;
    status(ctx)?;
    let main_before_a = ctx.find(&main_a["id"])?.ok_or("Main pair A missing")?["rect"].clone();
    let main_before_b = ctx.find(&main_b["id"])?.ok_or("Main pair B missing")?["rect"].clone();
    let main_reply = Command::new(&ctx.swaymsg)
        .args([
            "-r",
            &format!("lumen_pair create {} {}", main_a["id"], main_b["id"]),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        main_reply.status.success(),
        format!(
            "Primary pair refused in coupled mode: {}",
            String::from_utf8_lossy(&main_reply.stdout)
        ),
    )?;
    need(
        ctx.find(&main_a["id"])?.ok_or("Main pair missing")?["lumen_pair"]["partner"]
            == main_b["id"],
        "Primary pair was unavailable during coupling",
    )?;
    Ok((main_a, main_b, main_before_a, main_before_b))
}
pub(super) fn leave(ctx: &Context, pair: (Value, Value, Value, Value)) -> Result<()> {
    let (main_a, main_b, main_before_a, main_before_b) = pair;
    ctx.checked(&format!("lumen_pair leave {}", main_a["id"]))?;
    ctx.checked(&format!("lumen_pair leave {}", main_b["id"]))?;
    wait("primary pair geometry restoration", || {
        let a = ctx.find(&main_a["id"])?.ok_or("Main pair A disappeared")?;
        let b = ctx.find(&main_b["id"])?.ok_or("Main pair B disappeared")?;
        Ok((a["rect"] == main_before_a && b["rect"] == main_before_b).then_some(()))
    })?;
    Ok(())
}
