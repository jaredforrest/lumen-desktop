use super::*;

pub(super) fn disabled(ctx: &mut Context) -> Result<()> {
    wait("selector state and two outputs", || {
        let v = ctx.ui()?;
        Ok((truth(&v["state"]["available"])
            && v["surfaces"].as_array().is_some_and(|a| a.len() == 2))
        .then_some(()))
    })?;
    ensure(
        !truth(&ctx.ui()?["state"]["enabled"])
            && ctx.ui()?["surfaces"]
                .as_array()
                .ok_or("Surfaces")?
                .iter()
                .all(|s| !truth(&s["visible"])),
        "Selector was visible while mode disabled",
    )?;
    Ok(())
}

pub(super) fn enable(ctx: &mut Context) -> Result<()> {
    ctx.group_action("on")?;
    wait("selectors concealed on both outputs", || {
        Ok(ctx.ui()?["surfaces"]
            .as_array()
            .filter(|a| {
                a.iter()
                    .all(|s| truth(&s["visible"]) && !truth(&s["revealed"]))
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn reveal(ctx: &mut Context, initial: &Value) -> Result<()> {
    ctx.pointer_start()?;
    ctx.move_pointer(2., 300.)?;
    wait("first selector edge reveal", || {
        Ok(truth(&surface(ctx, FIRST)?["revealed"]).then_some(()))
    })?;
    ensure(
        !truth(&surface(ctx, FIRST)?["keyboard"]) && ctx.groups()?["revision"] == *initial,
        "Pointer reveal wrote membership",
    )?;
    Ok(())
}

pub(super) fn verify_surface(ctx: &mut Context, initial_h2: &Value) -> Result<()> {
    let first_surface = surface(ctx, FIRST)?;
    let workspace = first_surface["capture"]["workspace"].clone();
    let expected: Vec<Value> = ctx.groups()?["groups"]
        .as_array()
        .ok_or("Groups")?
        .iter()
        .filter(|g| g["workspace"] == workspace)
        .map(|g| g["id"].clone())
        .collect();
    let rows: Vec<Value> = first_surface["rows"]
        .as_array()
        .ok_or("Rows")?
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    ensure(
        expected.len() == rows.len()
            && expected.iter().all(|id| rows.contains(id))
            && !expected.contains(initial_h2),
        "Visible desktop selector scope incorrect",
    )?;
    ctx.picture("recent-groups.png")?;
    Ok(())
}

pub(super) fn leave(ctx: &mut Context, initial: &Value) -> Result<()> {
    ctx.move_pointer(700., 700.)?;
    wait("selector leave", || {
        Ok((!truth(&surface(ctx, FIRST)?["revealed"])).then_some(()))
    })?;
    ensure(
        ctx.groups()?["revision"] == *initial,
        "Pointer leave wrote membership",
    )?;
    Ok(())
}
