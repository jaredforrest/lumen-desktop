use super::*;
pub(super) fn keyboard(
    ctx: &mut Context,
    all: &[String],
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    ctx.move_pointer((30.0, 400.0))?;
    let mut keyboard = physical_keyboard::Keyboard::start(ctx, "dock-keyboard.log")?;
    select(ctx, all, &mut keyboard)?;
    escape(ctx, &mut keyboard)?;
    empty(ctx)?;
    ctx.ipc("emptyDock", &["false"])?;
    wait("Dock model restored", || {
        Ok((keys(&state(ctx)?)? == all).then_some(()))
    })?;
    need(
        writes(ctx)?.is_empty()
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Keyboard cancellation dispatched an action",
    )?;
    checks.push("Keyboard selection magnifies its own tile; Escape and model removal release focus without activation");
    Ok(())
}
fn select(
    ctx: &mut Context,
    all: &[String],
    keyboard: &mut physical_keyboard::Keyboard,
) -> Result<()> {
    ctx.ipc("focusDock", &[])?;
    wait("Dock keyboard focus", || {
        Ok((state(ctx)?["keyboardMode"] == true).then_some(()))
    })?;
    keyboard.key("End")?;
    wait("Keyboard magnification follows selection", || {
        let row = state(ctx)?;
        Ok((row["hovered"] == row["pointerSlot"]
            && row["keyboardIndex"].as_u64() == Some(all.len() as u64 - 1))
        .then_some(()))
    })?;
    ctx.ipc("refreshDock", &[])?;
    pause(200);
    need(
        state(ctx)?["keyboardMode"] == true
            && state(ctx)?["keyboardIndex"].as_u64() == Some(all.len() as u64 - 1),
        "Ordinary Dock model refresh cancelled the selected keyboard item",
    )?;
    Ok(())
}
fn empty(ctx: &mut Context) -> Result<()> {
    ctx.ipc("focusDock", &[])?;
    wait("Dock keyboard refocus", || {
        Ok((state(ctx)?["keyboardMode"] == true).then_some(()))
    })?;
    ctx.ipc("emptyDock", &["true"])?;
    wait("Removed keyboard model cancels selection", || {
        let row = state(ctx)?;
        Ok((keys(&row)?.is_empty() && row["keyboardMode"] == false).then_some(()))
    })?;
    ctx.ipc("focusDock", &[])?;
    need(
        state(ctx)?["keyboardMode"] == false,
        "Empty Dock claimed keyboard focus",
    )?;
    Ok(())
}
fn escape(ctx: &mut Context, keyboard: &mut physical_keyboard::Keyboard) -> Result<()> {
    keyboard.key("Escape")?;
    wait("Dock Escape dismisses keyboard mode", || {
        let row = state(ctx)?;
        Ok((row["keyboardMode"] == false
            && row["hovered"] == -1
            && row["pointerSlot"] == -1
            && row["popupOwner"] == "")
            .then_some(()))
    })?;
    Ok(())
}
