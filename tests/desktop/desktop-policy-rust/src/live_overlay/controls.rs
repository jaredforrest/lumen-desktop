use super::*;
fn focus(ctx: &Context, family: &str) -> Result<()> {
    if family == "switcher" {
        ctx.key(&["-k", "Right"])?;
        wait("physical switcher selection", || {
            Ok((state(ctx)?["selected"] == 1).then_some(()))
        })?;
    } else {
        wait("overlay focus target", || {
            Ok((ctx.ipc("focusTarget", &[])? == "true").then_some(()))
        })?;
        if family == "launcher" || family == "overview" {
            ctx.key(&["First"])?;
            wait("physical overlay query", || {
                Ok((state(ctx)?["query"] == "First").then_some(()))
            })?;
        }
    }
    if family == "overview" {
        wait("Overview populated ordinary window", || {
            Ok((state(ctx)?["overview"]["count"] == 1).then_some(()))
        })?;
    }
    Ok(())
}
pub(super) fn open(ctx: &Context, family: &str) -> Result<()> {
    ctx.ipc("open", &[family])?;
    wait("mapped live overlay", || {
        let row = state(ctx)?;
        Ok((row["family"] == family
            && row["visible"] == true
            && row["body"]["width"]
                .as_f64()
                .is_some_and(|width| width > 0.0))
        .then_some(()))
    })?;
    focus(ctx, family)
}
fn management(ctx: &Context, checks: &mut Vec<Value>) -> Result<()> {
    let has_assignment = |row: &Value| {
        row["texts"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|item| item["text"] == "Assign Application"))
    };
    need(
        !has_assignment(&state(ctx)?),
        "Overview initially exposes desktop management",
    )?;
    need(
        ctx.ipc("focusManagement", &[])? == "true",
        "Management disclosure cannot receive keyboard focus",
    )?;
    ctx.key(&["-k", "space"])?;
    wait("Overview desktop management shown", || {
        Ok(has_assignment(&state(ctx)?).then_some(()))
    })?;
    ctx.picture("overview-management.png")?;
    ctx.key(&["-k", "space"])?;
    wait("Overview desktop management hidden", || {
        Ok((!has_assignment(&state(ctx)?)).then_some(()))
    })?;
    ctx.picture("overview-everyday.png")?;
    checks.push(json!({"family":"overview","managementDisclosure":"Actual keyboard activation reveals and hides the \
        existing assignment controls without invoking a management action"}));
    Ok(())
}
pub(super) fn close(ctx: &Context, family: &str, checks: &mut Vec<Value>) -> Result<()> {
    need(
        state(ctx)?["actions"] == json!([]),
        "Overlay invoked action during appearance changes",
    )?;
    if family == "overview" {
        management(ctx, checks)?;
    }
    if family == "controls" || family == "notifications" {
        ctx.key(&["-k", "Return"])?;
        let expected = if family == "controls" {
            "settings"
        } else {
            "default"
        };
        wait("captured overlay action", || {
            Ok((state(ctx)?["actions"] == json!([expected])).then_some(()))
        })?;
    } else {
        ctx.key(&["-k", "Escape"])?;
        wait("overlay Escape cancellation", || {
            Ok((state(ctx)?["visible"] == false).then_some(()))
        })?;
    }
    Ok(())
}
