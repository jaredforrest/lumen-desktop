use super::*;
pub(super) fn cancel(
    ctx: &mut Context,
    initial: &Value,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    point(ctx, "files")?;
    ctx.press()?;
    ctx.move_pointer((
        (1280.0 - initial["width"].as_f64().ok_or("Dock width")?) / 2.0 + 3.0,
        center(ctx, "files")?.1,
    ))?;
    ctx.release()?;
    after_blank(ctx)?;
    checks.push("A non-draggable item released on blank shelf retires its press and neighbour tooltips recover");
    popup(ctx)?;
    checks.push(
        "A competing popup cancels held Dock dragging and exclusive keyboard ownership without a release action");
    Ok(())
}
pub(super) fn held_edit(
    ctx: &mut Context,
    original_pins: &[String],
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let (changed_pins, applied) = apply(ctx)?;
    let retired = wait("Held changed preferences retire capture", || {
        let row = state(ctx)?;
        Ok((row["busy"] == false
            && pins(&row)? == changed_pins
            && row["pressedKey"] == ""
            && row["intentValid"] == false
            && row["dragging"] == false)
            .then_some(row))
    })?;
    release(ctx)?;
    let intentional = restore(ctx, original_pins, &changed_pins)?;
    save(
        &ctx.opt.output.join("held-apply-negative.json"),
        &json!({"applying":applied,"retired":retired,"writes":intentional}),
    )?;
    checks.push("Actual applying and changed preferences retire held capture without retargeting on release");
    Ok(())
}
fn after_blank(ctx: &mut Context) -> Result<()> {
    wait("Blank shelf release retires press", || {
        let row = state(ctx)?;
        Ok(
            (row["pressedKey"] == "" && row["intentValid"] == false && row["dragging"] == false)
                .then_some(()),
        )
    })?;
    point(ctx, "b")?;
    wait("Tooltip recovers after blank release", || {
        let row = state(ctx)?;
        Ok((row["tipVisible"] == true && row["tip"] == "b").then_some(()))
    })?;
    need(
        writes(ctx)?.is_empty()
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Blank release dispatched an action",
    )?;
    Ok(())
}
fn popup(ctx: &mut Context) -> Result<()> {
    drag(ctx, "a", "c")?;
    ctx.ipc("dismissDock", &[])?;
    wait("Competing popup cancels Dock grab", || {
        let row = state(ctx)?;
        Ok((row["dragging"] == false
            && row["pressedKey"] == ""
            && row["intentValid"] == false
            && row["keyboardMode"] == false)
            .then_some(()))
    })?;
    ctx.release()?;
    need(
        writes(ctx)?.is_empty()
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Dismissed Dock drag dispatched on release",
    )?;
    Ok(())
}
fn apply(ctx: &mut Context) -> Result<(Vec<&'static str>, Value)> {
    let changed_pins = vec!["fixture-c", "fixture-b", "fixture-a", "unknown-retained"];
    point(ctx, "a")?;
    ctx.press()?;
    wait("Held apply negative press", || {
        Ok((state(ctx)?["pressed"] == true).then_some(()))
    })?;
    settings_request(ctx, "applyPins", &[&pin_argument(&changed_pins)?])?;
    let applied = wait("Actual held edit applying", || {
        let row = state(ctx)?;
        Ok((row["busy"] == true && row["applying"] == true).then_some(row))
    })?;
    Ok((changed_pins, applied))
}
fn release(ctx: &mut Context) -> Result<()> {
    ctx.move_pointer(center(ctx, "c")?)?;
    ctx.release()?;
    need(
        writes(ctx)?.len() == 1
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Changed-capture release must never retarget or write",
    )?;
    Ok(())
}
fn restore(ctx: &Context, original_pins: &[String], changed_pins: &[&str]) -> Result<Vec<Value>> {
    settings_request(ctx, "applyPins", &[&pin_argument(&original_pins)?])?;
    wait("Restore explicit private pin edit", || {
        let row = state(ctx)?;
        Ok((row["busy"] == false && pins(&row)? == original_pins).then_some(()))
    })?;
    let intentional = writes(ctx)?;
    need(
        intentional.len() == 2
            && intentional[0]["value"] == json!(changed_pins)
            && intentional[1]["value"] == json!(original_pins),
        "Only the two explicit negative-case edits are permitted",
    )?;
    Ok(intentional)
}
