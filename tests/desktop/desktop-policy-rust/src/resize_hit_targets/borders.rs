use super::*;
fn position(
    ctx: &mut Context,
    pair: &Pair,
    (ox, oy): (i64, i64),
    h: i64,
    v: i64,
) -> Result<(Value, Value)> {
    move_window(ctx, &pair.target_id, (ox + 220, oy + 180), (300, 230))?;
    let target_node = ack(ctx, &pair.target_id, &pair.target_path)?;
    let target_frame = frame(&target_node)?;
    move_window(ctx, &pair.neighbor_id, (ox + 10, oy + 20), (184, 154))?;
    let neighbor_node = ack(ctx, &pair.neighbor_id, &pair.neighbor_path)?;
    let neighbor_frame = frame(&neighbor_node)?;
    let nx = if h < 0 {
        target_frame.x - neighbor_frame.width - 8
    } else if h > 0 {
        target_frame.x + target_frame.width + 8
    } else {
        target_frame.x
    };
    let ny = if v < 0 {
        target_frame.y - neighbor_frame.height - 8
    } else if v > 0 {
        target_frame.y + target_frame.height + 8
    } else {
        target_frame.y
    };
    move_window(ctx, &pair.neighbor_id, (nx, ny), (184, 154))?;
    let neighbor_node = ack(ctx, &pair.neighbor_id, &pair.neighbor_path)?;
    focus(ctx, &pair.target_id)?;
    let target_node = ack(ctx, &pair.target_id, &pair.target_path)?;
    Ok((target_node, neighbor_node))
}
fn acknowledge(ctx: &Context, pair: &Pair, before: Edges, h: i64, v: i64) -> Result<Value> {
    let after_node = wait("native frame resize", || {
        let Some(row) = configured(ctx, &pair.target_id, &pair.target_path)? else {
            return Ok(None);
        };
        let after = edges(frame(&row)?);
        let moved = (h >= 0 || after.left < before.left)
            && (h <= 0 || after.right > before.right)
            && (v >= 0 || after.top < before.top)
            && (v <= 0 || after.bottom > before.bottom);
        Ok((moved && still(before, after, h, v)).then_some(row))
    })?;
    Ok(after_node)
}
pub(super) struct Display<'a> {
    pub origin: (i64, i64),
    pub output: &'a str,
    pub scale: f64,
}
pub(super) fn resize(
    ctx: &mut Context,
    pair: &Pair,
    display: Display<'_>,
    direction: (&str, i64, i64),
    rapid: bool,
) -> Result<Value> {
    let Display {
        origin,
        output,
        scale,
    } = display;
    let (label, h, v) = direction;
    let (target_node, neighbor_node) = position(ctx, pair, origin, h, v)?;
    let before = edges(frame(&target_node)?);
    let neighbor_before = frame(&neighbor_node)?;
    let target_counts = counts(&pair.target_path)?;
    let neighbor_counts = counts(&pair.neighbor_path)?;
    let (x, y) = sample(&target_node, h, v)?;
    save(
        &ctx.opt.output.join("active-case.json"),
        &json!({"output":output,"scale":scale,"direction":label,
                "point":{"x":x,"y":y},"before":captured(&target_node),"neighbor":captured(&neighbor_node),
                "inputMode":if rapid {"two-motion-rapid-release"} else {"single-motion"}}),
    )?;
    drag(ctx, (x, y), (h * 32, v * 24), rapid)?;
    let after_node = acknowledge(ctx, pair, before, h, v)?;
    let after = edges(frame(&after_node)?);
    need(
        still(before, after, h, v),
        format!("Opposite frame edge moved {label} {before:?} {after:?}"),
    )?;
    verify_isolation(
        ctx,
        pair,
        neighbor_before,
        (target_counts, neighbor_counts),
        label,
    )?;
    Ok(
        json!({"output":output,"scale":scale,"direction":label,"point":{"x":x,"y":y},
                "before":captured(&target_node),"after":captured(&after_node),
                "neighborBefore":captured(&neighbor_node),"neighborAfter":captured(&node(ctx,&pair.neighbor_id)?),
                "clientCounts":{"target":target_counts,"neighbor":neighbor_counts}}),
    )
}
fn verify_isolation(
    ctx: &Context,
    pair: &Pair,
    neighbor_before: Frame,
    (target_counts, neighbor_counts): ((i64, i64), (i64, i64)),
    label: &str,
) -> Result<()> {
    need(
        frame(&node(ctx, &pair.neighbor_id)?)? == neighbor_before
            && node(ctx, &pair.target_id)?["focused"] == true
            && counts(&pair.target_path)? == target_counts
            && counts(&pair.neighbor_path)? == neighbor_counts,
        format!("Neighbor or client input leaked during {label}"),
    )?;
    Ok(())
}

pub(super) const DIRECTIONS: [(&str, i64, i64); 8] = [
    ("left", -1, 0),
    ("right", 1, 0),
    ("top", 0, -1),
    ("bottom", 0, 1),
    ("top-left", -1, -1),
    ("top-right", 1, -1),
    ("bottom-left", -1, 1),
    ("bottom-right", 1, 1),
];

fn still(before: Edges, after: Edges, h: i64, v: i64) -> bool {
    let horizontal = if h < 0 {
        (after.right - before.right).abs() <= 1
    } else if h > 0 {
        (after.left - before.left).abs() <= 1
    } else {
        (after.left - before.left).abs() <= 1 && (after.right - before.right).abs() <= 1
    };
    let vertical = if v < 0 {
        (after.bottom - before.bottom).abs() <= 1
    } else if v > 0 {
        (after.top - before.top).abs() <= 1
    } else {
        (after.top - before.top).abs() <= 1 && (after.bottom - before.bottom).abs() <= 1
    };
    horizontal && vertical
}
