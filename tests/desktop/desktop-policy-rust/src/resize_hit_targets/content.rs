use super::*;
pub(super) fn click(ctx: &mut Context, pair: &Pair, (ox, oy): (i64, i64)) -> Result<Value> {
    let (target_node, before, neighbor_before) = position(ctx, pair, (ox, oy))?;
    let counts_before = counts(&pair.target_path)?;
    click_content(ctx, &target_node)?;
    wait("GTK target content input", || {
        Ok(
            (counts(&pair.target_path)? == (counts_before.0 + 1, counts_before.1 + 1))
                .then_some(()),
        )
    })?;
    need(
        frame(&node(ctx, &pair.target_id)?)? == before
            && frame(&node(ctx, &pair.neighbor_id)?)? == neighbor_before,
        "Content click resized a native frame",
    )?;
    Ok(target_node)
}
pub(super) fn covered(
    ctx: &mut Context,
    pair: &Pair,
    target_node: &Value,
    rapid: bool,
) -> Result<()> {
    let (x, y, neighbor_before, target_before) = cover(ctx, pair, target_node)?;
    let counts_before = counts(&pair.neighbor_path)?;
    drag(ctx, (x, y), (16, 0), rapid)?;
    wait("topmost GTK neighbor input", || {
        Ok(
            (counts(&pair.neighbor_path)? == (counts_before.0 + 1, counts_before.1 + 1))
                .then_some(()),
        )
    })?;
    need(
        frame(&node(ctx, &pair.target_id)?)? == target_before
            && frame(&node(ctx, &pair.neighbor_id)?)? == neighbor_before
            && node(ctx, &pair.neighbor_id)?["focused"] == true,
        "Covered target edge resized",
    )?;
    Ok(())
}
pub(super) fn minimum(
    ctx: &mut Context,
    pair: &Pair,
    (ox, oy): (i64, i64),
    rapid: bool,
) -> Result<()> {
    move_window(ctx, &pair.neighbor_id, (ox + 10, oy + 20), (184, 154))?;
    ack(ctx, &pair.neighbor_id, &pair.neighbor_path)?;
    focus(ctx, &pair.target_id)?;
    let target_node = ack(ctx, &pair.target_id, &pair.target_path)?;
    let (x, y) = sample(&target_node, 1, 1)?;
    drag(ctx, (x, y), (-200, -180), rapid)?;
    let small = wait("GTK minimum-size clamp", || {
        let Some(row) = configured(ctx, &pair.target_id, &pair.target_path)? else {
            return Ok(None);
        };
        Ok((row["window_rect"]["width"]
            .as_i64()
            .is_some_and(|v| v <= 200)
            && row["window_rect"]["height"]
                .as_i64()
                .is_some_and(|v| v <= 140))
        .then_some(row))
    })?;
    need(
        number(&small["window_rect"]["width"])? >= 180
            && number(&small["window_rect"]["height"])? >= 120,
        "GTK minimum-size constraint violated",
    )?;
    Ok(())
}
pub(super) fn client_resize(ctx: &Context, pair: &Pair) -> Result<()> {
    let before = frame(&ack(ctx, &pair.target_id, &pair.target_path)?)?;
    fs::write(pair.target_path.with_extension("resize"), "[400,260]")?;
    let grown = wait(
        "client-authored resize after interactive acknowledgement",
        || {
            let Some(row) = configured(ctx, &pair.target_id, &pair.target_path)? else {
                return Ok(None);
            };
            Ok(
                (row["window_rect"]["width"] == 400 && row["window_rect"]["height"] == 260)
                    .then_some(row),
            )
        },
    )?;
    need(
        frame(&grown)?.x == before.x && frame(&grown)?.y == before.y,
        "Client resize moved frame origin",
    )?;
    Ok(())
}
fn position(ctx: &mut Context, pair: &Pair, (ox, oy): (i64, i64)) -> Result<(Value, Frame, Frame)> {
    move_window(ctx, &pair.target_id, (ox + 220, oy + 180), (300, 230))?;
    let target_node = ack(ctx, &pair.target_id, &pair.target_path)?;
    let before = frame(&target_node)?;
    move_window(ctx, &pair.neighbor_id, (ox + 10, oy + 20), (184, 154))?;
    ack(ctx, &pair.neighbor_id, &pair.neighbor_path)?;
    focus(ctx, &pair.target_id)?;
    let neighbor_before = frame(&node(ctx, &pair.neighbor_id)?)?;
    Ok((target_node, before, neighbor_before))
}
fn cover(ctx: &Context, pair: &Pair, target_node: &Value) -> Result<(f64, f64, Frame, Frame)> {
    let (x, y) = sample(target_node, 1, 0)?;
    move_window(
        ctx,
        &pair.neighbor_id,
        (x as i64 - 40, y as i64 - 65),
        (184, 154),
    )?;
    ack(ctx, &pair.neighbor_id, &pair.neighbor_path)?;
    focus(ctx, &pair.neighbor_id)?;
    let neighbor_before = frame(&node(ctx, &pair.neighbor_id)?)?;
    let target_before = frame(&node(ctx, &pair.target_id)?)?;
    Ok((x, y, neighbor_before, target_before))
}
fn click_content(ctx: &mut Context, target_node: &Value) -> Result<()> {
    let x = number(&target_node["rect"]["x"])? + number(&target_node["window_rect"]["x"])? + 40;
    let y = number(&target_node["rect"]["y"])? + 40;
    ctx.move_pointer((x as f64, y as f64))?;
    ctx.press()?;
    ctx.release()?;
    Ok(())
}
