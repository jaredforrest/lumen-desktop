use super::*;

pub(super) fn press(ctx: &mut Context, id: &Value) -> Result<(Value, Value, (f64, f64))> {
    ctx.ipc("reveal", &[])?;
    let before = frame(ctx, id)?;
    let ui = ctx.ui()?;
    let p = point(ctx, &format!("desktop-window-card-drag-{id}"))?;
    ctx.move_pointer(p.0, p.1)?;
    ctx.press()?;
    wait("actual pressed captured card before owner refresh", || {
        let state: Value = serde_json::from_str(&ctx.ipc("cardState", &[&id.to_string()])?)?;
        save(
            &ctx.opt.output.join("card-before-disabled-refresh.json"),
            &state,
        )?;
        Ok((state["pressed"] == true && state["captured"] == true).then_some(()))
    })?;
    Ok((before, ui, p))
}

pub(super) fn disable(ctx: &mut Context, id: &Value) -> Result<Value> {
    let response: Value = serde_json::from_str(&ctx.ipc("refreshCard", &[&id.to_string()])?)?;
    save(
        &ctx.opt.output.join("card-disabled-refresh-response.json"),
        &response,
    )?;
    ensure(
        response["before"]["pressed"] == true && response["before"]["captured"] == true,
        "Owner refresh did not begin with an actual pressed captured card",
    )?;
    wait(
        "owner refresh disables and retires actual pressed card",
        || {
            let state: Value = serde_json::from_str(&ctx.ipc("cardState", &[&id.to_string()])?)?;
            save(
                &ctx.opt.output.join("card-observed-disabled-refresh.json"),
                &state,
            )?;
            Ok((state["enabled"] == false && state["captured"] == false).then_some(()))
        },
    )?;
    Ok(response)
}

pub(super) fn release(ctx: &mut Context, p: (f64, f64)) -> Result<()> {
    wait(
        "Owner refresh finishes after disabling pressed card",
        || {
            let ui = ctx.ui()?;
            Ok((ui["busy"] == false).then_some(()))
        },
    )?;
    ctx.move_pointer(p.0 + 20., p.1 + 2.)?;
    ctx.release()?;
    Ok(())
}

pub(super) fn confirm(
    ctx: &mut Context,
    id: &Value,
    before: &Value,
    ui: &Value,
    response: &Value,
) -> Result<()> {
    let after = frame(ctx, id)?;
    let final_ui = ctx.ui()?;
    save(
        &ctx.opt.output.join("card-disabled-press-cancel.json"),
        &json!({"before":before,"after":after,"uiBefore":ui,"uiAfter":final_ui,"actualDisabledCard":response}),
    )?;
    ensure(
        *before == after
            && final_ui["visible"] == true
            && final_ui["drag"]["active"] == false
            && final_ui["drag"]["commits"] == ui["drag"]["commits"],
        "Disabled pressed card replayed a drag/click after refresh",
    )
}
