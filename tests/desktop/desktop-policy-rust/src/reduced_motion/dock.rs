use super::*;
pub(super) fn measure(ctx: &mut Context, reduced: bool) -> Result<Value> {
    let base: Vec<f64> = state(ctx)?["dock"]["icons"]
        .as_array()
        .ok_or("Dock icons")?
        .iter()
        .map(|i| n(&i["width"]))
        .collect();
    ctx.ipc("beginTrace", &[])?;
    ctx.ipc("focusDock", &[])?;
    let row = ready(ctx, "Dock reveal and magnification", |r| {
        r["dock"]["active"] == true
            && r["dock"]["keyboard"] == true
            && r["dock"]["surfaceOpacity"] == 1
            && settled(r)
    })?;
    let dock_trace = trace(ctx)?;
    need(dock_trace["overflow"] == false, "Dock trace overflow")?;
    let targets: Vec<f64> = row["dock"]["icons"]
        .as_array()
        .ok_or("Dock targets")?
        .iter()
        .map(|i| n(&i["target"]))
        .collect();
    let intermediate = dock_trace["samples"]
        .as_array()
        .ok_or("Dock samples")?
        .iter()
        .any(|s| {
            s["widths"].as_array().is_some_and(|widths| {
                widths
                    .iter()
                    .zip(&base)
                    .zip(&targets)
                    .any(|((w, b), t)| n(w) > b.min(*t) + 0.01 && n(w) < b.max(*t) - 0.01)
            })
        });
    need(
        intermediate != reduced,
        format!("Dock motion trajectory mismatch {reduced}: {dock_trace}"),
    )?;
    Ok(dock_trace)
}
pub(super) fn cancel(ctx: &Context, keyboard: &mut Keyboard) -> Result<()> {
    keyboard.key("End")?;
    ready(ctx, "physical Dock End", |r| {
        r["dock"]["index"] == 1 && settled(r)
    })?;
    keyboard.key("Escape")?;
    ready(ctx, "physical Dock cancel", |r| {
        r["dock"]["keyboard"] == false && settled(r)
    })?;
    need(
        state(ctx)?["actions"] == json!([]),
        "Dock cancel activated action",
    )?;
    Ok(())
}
pub(super) fn open(ctx: &Context, keyboard: &mut Keyboard, pid: u32) -> Result<()> {
    ctx.ipc("focusDock", &[])?;
    ready(ctx, "Dock reopen", |r| {
        r["dock"]["active"] == true && r["dock"]["keyboard"] == true
    })?;
    keyboard.key("Home")?;
    keyboard.key("Return")?;
    ready(ctx, "physical Help activation", |r| {
        r["help"]["active"] == true && r["help"]["search"] == true
    })?;
    need(
        help(ctx, pid)?.is_some() && state(ctx)?["actions"] == json!(["help"]),
        "Help native window/action missing",
    )?;
    Ok(())
}
pub(super) fn search(ctx: &Context, keyboard: &mut Keyboard, pid: u32) -> Result<()> {
    keyboard.text("Dock")?;
    ready(ctx, "physical Help query", |r| r["help"]["query"] == "Dock")?;
    keyboard.key("Escape")?;
    ready(ctx, "physical Help close", |r| {
        r["help"]["visible"] == false
    })?;
    need(help(ctx, pid)?.is_none(), "Help native window remained")?;
    Ok(())
}
pub(super) fn reopen(ctx: &Context, keyboard: &mut Keyboard) -> Result<()> {
    ctx.ipc("focusDock", &[])?;
    ready(ctx, "third Dock open", |r| {
        r["dock"]["active"] == true && r["dock"]["keyboard"] == true
    })?;
    keyboard.key("Home")?;
    keyboard.key("Return")?;
    ready(ctx, "Help reopen", |r| r["help"]["active"] == true)?;
    need(
        state(ctx)?["help"]["query"] == "Dock",
        "Help query not retained",
    )?;
    Ok(())
}
