use super::*;
pub(super) fn replaced(ctx: &mut Context, docs: &Path, child: &Path) -> Result<&'static str> {
    hold(ctx, docs, child)?;
    replace(child, ctx)?;
    let previous = state(ctx)?["filesPath"].clone();
    let history = state(ctx)?["filesHistory"].clone();
    ipc(ctx, "releaseDirectory", &[])?;
    wait("replaced directory rejected", || {
        let row = state(ctx)?;
        Ok((row["filesVisible"] == true
            && row["filesBusy"] == false
            && row["filesError"].as_str().is_some_and(|v| !v.is_empty()))
        .then_some(()))
    })?;
    need(
        state(ctx)?["filesPath"] == previous
            && state(ctx)?["filesHistory"] == history
            && !state(ctx)?["filesRows"]
                .as_array()
                .is_some_and(|v| v.contains(&json!("replacement.txt"))),
        "Stale directory committed Files state",
    )?;
    Ok("Delayed owned directory handoff refuses replaced target")
}
pub(super) fn fresh(ctx: &mut Context, docs: &Path, child: &Path) -> Result<&'static str> {
    ipc(ctx, "closeFiles", &[])?;
    ipc(ctx, "hold", &["false"])?;
    show(ctx, docs, "list")?;
    press(ctx, &path(child))?;
    ctx.release()?;
    wait("fresh child directory", || {
        let row = state(ctx)?;
        Ok((row["filesVisible"] == true
            && row["filesBusy"] == false
            && row["filesPath"] == path(child))
        .then_some(()))
    })?;
    need(
        state(ctx)?["filesRows"] == json!(["replacement.txt"]),
        "Fresh child listing wrong",
    )?;
    Ok("Fresh directory selection opens Files through anchored listing")
}
pub(super) fn grid(ctx: &mut Context, huge: &Path) -> Result<&'static str> {
    ipc(ctx, "closeFiles", &[])?;
    let row = show(ctx, huge, "grid")?;
    need(
        row["grid"] == true
            && row["limited"] == true
            && row["rowCount"] == 5000
            && row["total"] == 5000,
        "Huge grid limit wrong",
    )?;
    footer(ctx)?;
    ctx.move_pointer(center(&point(ctx, "@grid")?)?)?;
    ctx.pointer_command("w 5")?;
    wait("huge stack scroll", || {
        Ok((state(ctx)?["scrollY"].as_f64().is_some_and(|v| v > 0.0)).then_some(()))
    })?;
    ctx.picture("huge-stack.png")?;
    Ok("Large grid is limited, scrollable, and has reachable folder action")
}
pub(super) fn recover(ctx: &mut Context, huge: &Path) -> Result<&'static str> {
    kill_listing(ctx, huge)?;
    wait("listing child death", || {
        let row = state(ctx)?;
        Ok(
            (row["error"].as_str().is_some_and(|v| !v.is_empty()) && row["listing"] == false)
                .then_some(()),
        )
    })?;
    need(
        state(ctx)?["rows"].as_array().is_some_and(|v| v.is_empty())
            && state(ctx)?["facts"].is_null(),
        "Killed listing retained rows",
    )?;
    ipc(ctx, "holdListing", &["false"])?;
    ipc(ctx, "reload", &[])?;
    wait("explicit listing recovery", || {
        let row = state(ctx)?;
        Ok(
            (row["listing"] == false && row["rowCount"] == 5000 && !row["facts"].is_null())
                .then_some(()),
        )
    })?;
    Ok("Listing child death reports unavailable, then explicit reload restores rows")
}
fn replace(child: &Path, ctx: &Context) -> Result<()> {
    let retired = ctx.root.0.join("retired-child");
    fs::rename(&child, &retired)?;
    fs::create_dir(&child)?;
    fs::write(child.join("replacement.txt"), "replacement")?;
    Ok(())
}

fn hold(ctx: &mut Context, docs: &Path, child: &Path) -> Result<()> {
    let row = show(ctx, docs, "list")?;
    ipc(ctx, "hold", &["true"])?;
    press(ctx, &path(child))?;
    ctx.release()?;
    wait("captured child held", || {
        Ok((state(ctx)?["held"].is_object()).then_some(()))
    })?;
    let expected_facts = row["rows"]
        .as_array()
        .ok_or("Missing child rows")?
        .iter()
        .find(|r| r["path"] == path(child))
        .ok_or("Missing child row")?["facts"]
        .clone();
    need(
        state(ctx)?["held"]["facts"] == expected_facts,
        "Captured child facts changed",
    )?;
    Ok(())
}
fn footer(ctx: &Context) -> Result<()> {
    let footer = point(ctx, "@footer")?;
    need(
        footer["y"]
            .as_f64()
            .is_some_and(|v| v >= 0.0 && v + footer["height"].as_f64().unwrap_or(1000.0) <= 900.0),
        "Huge stack footer out of output",
    )?;
    Ok(())
}
fn kill_listing(ctx: &Context, huge: &Path) -> Result<()> {
    ipc(ctx, "holdListing", &["true"])?;
    ipc(ctx, "presentFolder", &[&path(huge), "list"])?;
    wait("listing child held", || {
        Ok((state(ctx)?["listing"] == true).then_some(()))
    })?;
    need(
        ipc(ctx, "killListing", &[])? == "true",
        "Could not kill held listing child",
    )?;
    Ok(())
}
