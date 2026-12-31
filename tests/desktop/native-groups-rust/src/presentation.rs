use super::*;
fn window(ctx: &Context, n: usize) -> Result<Value> {
    ctx.window(n)?
        .ok_or_else(|| fail(format!("Presentation window {n} absent")))
}
fn focus(ctx: &Context, n: usize) -> Result<()> {
    ctx.sway(&format!("[con_id={}] focus", window(ctx, n)?["id"]), true)
}
fn masks(ctx: &Context) -> Result<Vec<bool>> {
    (0..4)
        .map(|n| {
            window(ctx, n)?["lumen_state"]["group_hidden"]
                .as_bool()
                .ok_or_else(|| fail("Native group visibility missing"))
        })
        .collect()
}
fn expected(ctx: &Context, wanted: &[bool]) -> Result<()> {
    wait("exact per-application scene masks", || {
        Ok((masks(ctx)? == wanted).then_some(()))
    })
}
fn mode(ctx: &Context, value: &str) -> Result<()> {
    ctx.ipc("desired", &[value])?;
    wait("live preference applied and acknowledged", || {
        let ui = ctx.ui()?;
        Ok((ctx.groups()?["window_mode"] == value
            && ui["state"]["windowMode"] == value
            && ui["worker"] == false
            && ui["error"] == "")
            .then_some(()))
    })
}
fn placements(ctx: &Context) -> Result<Value> {
    Ok(Value::Array((0..4).map(|n|{
        let w=window(ctx,n)?;
        let mut state=w["lumen_state"].clone();
        state.as_object_mut().ok_or("Native placement state missing")?.remove("group_hidden");
        ensure(state["minimised"].is_boolean() && state["hidden"].is_boolean(),
            "Native independent visibility facts absent")?;
        Ok(json!({"id":w["id"],"pid":w["pid"],"app_id":w["app_id"],"rect":w["rect"],"window_rect":w["window_rect"],
                    "floating":w["floating"],"fullscreen_mode":w["fullscreen_mode"],"state":state}))
    }).collect::<Result<Vec<_>>>()?))
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let mut checks = Vec::new();
    modes::capability(ctx)?;
    modes::configure(ctx)?;
    let geometry = modes::arrange(ctx)?;
    modes::mask(ctx, &geometry)?;
    checks.push("Default all mode preserves all members; live one mode selects one root per native application, not \
        per PID, and owner dialogs follow that root without geometry mutation");
    modal_and_fullscreen(ctx)?;
    checks.push("Actual modal child receives redirected focus; fullscreen suspends masking and mode changes preserve \
        fullscreen and independent minimized restoration");
    modes::toggle(ctx)?;
    checks.push("Actual native focus cycles same-application roots; focus observed in all and disabled modes remains \
        available when presentation is enabled");
    settings::stale(ctx)?;
    let li = settings::lock(ctx)?;
    settings::reject_locked(ctx, li)?;
    checks.push("Stale revision and malformed mode reject without state changes; actual session lock blocks both \
        native and live preference dispatch, and latest desired mode applies after unlock");
    settings::open(ctx)?;
    settings::persist(ctx)?;
    checks.push("Actual accessible Settings combo receives physical keyboard selection, dispatches only canonical \
        preference enum, and retains the selected value on reopening");
    save(
        &ctx.opt.output.join("final-native.json"),
        &ctx.native("get_tree")?,
    )?;
    ctx.result(&checks)
}
mod modes;
mod settings;

fn modal_and_fullscreen(ctx: &mut Context) -> Result<()> {
    let client = modes::modal(ctx)?;

    modes::restore(ctx, client)?;

    modes::fullscreen(ctx)?;

    modes::hide(ctx)?;

    Ok(())
}
