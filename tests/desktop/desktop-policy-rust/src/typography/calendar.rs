use super::*;
fn open(ctx: &Context, palette: &Value) -> Result<()> {
    ctx.ipc("showConsumer", &["Calendar"])?;
    wait("Calendar owned window", || {
        Ok((state(ctx, "Calendar")?["active"] == true).then_some(()))
    })?;
    need(
        state(ctx, "Calendar")?["configuredFamily"] == palette["font"]
            && state(ctx, "Calendar")?["resolvedFamily"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
            && (ctx.opt.font_config.is_none()
                || state(ctx, "Calendar")?["resolvedFamily"] == palette["font"]),
        "Calendar font mismatch",
    )?;
    Ok(())
}
fn navigate(ctx: &Context) -> Result<()> {
    ctx.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
    wait("physical Calendar search focus", || {
        Ok((state(ctx, "Calendar")?["search"]["focused"] == true).then_some(()))
    })?;
    ctx.ipc("focusLastDay", &[])?;
    wait("last visible calendar day", || {
        Ok((state(ctx, "Calendar")?["dayRevealed"] == true).then_some(()))
    })?;
    let before = state(ctx, "Calendar")?["focus"]["date"].clone();
    ctx.key(&["-k", "Left"])?;
    wait("physical calendar date navigation", || {
        let row = state(ctx, "Calendar")?;
        Ok((row["focus"]["date"].is_string()
            && row["focus"]["date"] != before
            && row["selected"] == row["focus"]["date"]
            && row["dayRevealed"] == true)
            .then_some(()))
    })?;
    Ok(())
}
fn month_boundary(ctx: &Context) -> Result<()> {
    let before_weeks = state(ctx, "Calendar")?["weeks"].clone();
    ctx.key(&["-k", "Right"])?;
    wait("forward month boundary", || {
        let row = state(ctx, "Calendar")?;
        Ok((row["selected"] == "2026-11-01"
            && row["focus"]["date"] == "2026-11-01"
            && row["dayRevealed"] == true
            && row["weeks"] != before_weeks)
            .then_some(()))
    })?;
    ctx.key(&["-k", "Left"])?;
    wait("backward month boundary", || {
        let row = state(ctx, "Calendar")?;
        Ok((row["selected"] == "2026-10-31"
            && row["focus"]["date"] == "2026-10-31"
            && row["dayRevealed"] == true
            && row["weeks"] == before_weeks)
            .then_some(()))
    })?;
    Ok(())
}
fn cancel_focus(ctx: &Context) -> Result<()> {
    for kind in ["view", "window", "search"] {
        ctx.ipc("runFocusCancellation", &[kind])?;
        wait("queued Calendar focus cancellation", || {
            Ok((ctx.ipc("cancellation", &[])? != "pending").then_some(()))
        })?;
        need(
            ctx.ipc("cancellation", &[])? == "passed",
            format!("Calendar {kind} focus escaped"),
        )?;
        if kind == "window" {
            replacement_search(ctx)?;
        }
        ctx.ipc("resetCalendar", &[])?;
        ctx.ipc("showConsumer", &["Calendar"])?;
        wait("Calendar after focus cancellation", || {
            Ok((state(ctx, "Calendar")?["active"] == true).then_some(()))
        })?;
    }
    Ok(())
}
fn inspector(ctx: &Context) -> Result<()> {
    ctx.ipc("inspect", &[])?;
    wait("Calendar inspector", || {
        Ok((state(ctx, "Calendar")?["inspector"] == true).then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    wait("Calendar inspector cancellation", || {
        Ok((state(ctx, "Calendar")?["inspector"] == false).then_some(()))
    })?;
    Ok(())
}
pub(super) fn check(ctx: &Context, palette: &Value, mode: &str) -> Result<Value> {
    open(ctx, palette)?;
    constrain(ctx, "Calendar")?;
    navigate(ctx)?;
    month_boundary(ctx)?;
    cancel_focus(ctx)?;
    inspector(ctx)?;
    ctx.picture(&format!("typography-{mode}-calendar.png"))?;
    Ok(
        json!({"mode":mode,"consumer":"Calendar","state":state(ctx,"Calendar")?,
                "physicalInput":["search","day-navigation","month-boundary","focus-cancellation","inspector-cancel"]}),
    )
}

fn replacement_search(ctx: &Context) -> Result<()> {
    wait("replacement Files window", || {
        Ok((state(ctx, "Files")?["active"] == true).then_some(()))
    })?;
    ctx.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
    wait("replacement Files search focus", || {
        Ok((state(ctx, "Files")?["search"]["focused"] == true).then_some(()))
    })?;
    Ok(())
}
