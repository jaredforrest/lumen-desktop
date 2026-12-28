use super::*;
pub(super) fn escape(
    ctx: &mut Context,
    output: &Value,
    original_order: &[Value],
    first_name: &str,
    last_name: &str,
) -> Result<()> {
    ctx.move_pointer(point(ctx, &first_name, 0.5)?)?;
    ctx.press()?;
    ctx.move_pointer(point(ctx, &last_name, 0.5)?)?;
    wait("editing drag", || {
        Ok((ctx.ui()?["editing"] == true).then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    ctx.release()?;
    need(
        order(ctx, &output)? == original_order && ctx.ui()?["visible"] == true,
        "Escape drag changed order",
    )?;
    Ok(())
}
pub(super) fn outside(
    ctx: &mut Context,
    output: &Value,
    original_order: &[Value],
    first_name: &str,
    last_name: &str,
) -> Result<()> {
    ctx.move_pointer(point(ctx, &first_name, 0.5)?)?;
    ctx.press()?;
    let end = point(ctx, &last_name, 0.5)?;
    ctx.move_pointer(end)?;
    ctx.move_pointer((end.0, end.1 + 70.))?;
    ctx.release()?;
    need(
        order(ctx, &output)? == original_order && ctx.ui()?["visible"] == true,
        "Outside release changed order",
    )?;
    Ok(())
}
pub(super) fn commit(
    ctx: &mut Context,
    output: &Value,
    original_order: &[Value],
    first_name: &str,
    last_name: &str,
) -> Result<Vec<Value>> {
    ctx.move_pointer(point(ctx, &first_name, 0.5)?)?;
    ctx.press()?;
    ctx.move_pointer(point(ctx, &last_name, 0.5)?)?;
    need(
        order(ctx, &output)? == original_order,
        "Drag preview wrote policy",
    )?;
    ctx.release()?;
    wait("committed pointer order", || {
        Ok((order(ctx, &output)? != original_order).then_some(()))
    })?;
    wait("Overview after pointer reorder", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    let reordered = order(ctx, &output)?;
    Ok(reordered)
}
pub(super) fn preview(ctx: &mut Context, output: &Value, reordered: &[Value]) -> Result<()> {
    need(
        ctx.ipc("click", &["Move desktop left"])? == "true",
        "Keyboard reorder control absent",
    )?;
    wait("keyboard reorder preview", || {
        Ok((ctx.ui()?["editing"] == true).then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    need(
        order(ctx, &output)? == reordered,
        "Escape wrote keyboard order",
    )?;
    Ok(())
}
pub(super) fn keyboard(ctx: &mut Context, output: &Value, reordered: &[Value]) -> Result<()> {
    need(
        ctx.ipc("click", &["Move desktop left"])? == "true",
        "Keyboard reorder control absent",
    )?;
    ctx.key(&["-k", "Return"])?;
    wait("keyboard preview closed", || {
        Ok((ctx.ui()?["editing"] == false).then_some(()))
    })?;
    wait("keyboard Overview settled", || {
        Ok((ctx.ui()?["busy"] == false).then_some(()))
    })?;
    wait("keyboard order committed", || {
        Ok((order(ctx, &output)? != reordered).then_some(()))
    })?;
    Ok(())
}
