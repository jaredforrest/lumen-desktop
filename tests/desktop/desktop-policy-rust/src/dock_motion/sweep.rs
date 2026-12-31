use super::*;
pub(super) fn samples(ctx: &mut Context, order: &[String], delay: u64) -> Result<Vec<Value>> {
    point(ctx, &order[0])?;
    let mut samples = vec![];
    for key in order.iter().skip(1) {
        move_continuous(ctx, center(ctx, key)?, delay)?;
        let row = wait("Dock neighbour tooltip", || {
            let row = state(ctx)?;
            Ok((row["hovered"].as_i64() == Some(index(&row, key)? as i64)
                && row["tipVisible"] == true
                && row["tip"] == *key)
                .then_some(row))
        })?;
        samples.push(json!({"key":key,"hovered":row["hovered"],"pointerSlot":row["pointerSlot"],"tip":row["tip"],
                    "tiles":row["tiles"]}));
    }
    Ok(samples)
}
pub(super) fn reset(ctx: &mut Context) -> Result<()> {
    ctx.move_pointer((30.0, 400.0))?;
    wait("Dock hover clear", || {
        let row = state(ctx)?;
        Ok((row["hovered"] == -1
            && row["pointerSlot"] == -1
            && row["tipVisible"] == false
            && row["tip"] == "")
            .then_some(()))
    })?;
    let row = wait("Dock tile reset", || {
        let row = state(ctx)?;
        Ok(settled(&row).then_some(row))
    })?;
    need(
        row["tiles"].as_array().ok_or("Tiles")?.iter().all(|t| {
            (t["width"].as_f64().unwrap_or(0.) - t["base"].as_f64().unwrap_or(0.)).abs() < 0.15
        }),
        "Dock tile did not reset",
    )?;
    Ok(())
}
pub(super) fn sweep(ctx: &mut Context, all: &[String]) -> Result<Vec<Value>> {
    let mut sweeps = vec![];
    for (delay, reverse) in [(40, false), (16, true), (4, false)] {
        let mut order = all.to_vec();
        if reverse {
            order.reverse()
        };
        let samples = samples(ctx, &order, delay)?;
        let row = endpoint(ctx, &order)?;
        sweeps.push(json!({"stepDelayMs":delay,"reverse":reverse,"samples":samples,"settled":row}));
        reset(ctx)?;
    }
    need(
        writes(ctx)?.is_empty()
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Motion mutated Dock",
    )?;
    Ok(sweeps)
}
fn endpoint(ctx: &Context, order: &[String]) -> Result<Value> {
    let row = wait("Dock endpoint settlement", || {
        let row = state(ctx)?;
        Ok(settled(&row).then_some(row))
    })?;
    need(
        row["hovered"].as_i64() == Some(index(&row, order.last().ok_or("No Dock items")?)? as i64)
            && (row["pointerSlot"].as_f64().ok_or("Pointer slot")?
                - row["hovered"].as_f64().ok_or("Hover")?)
            .abs()
                < 0.03,
        "Dock endpoint did not settle",
    )?;
    Ok(row)
}
