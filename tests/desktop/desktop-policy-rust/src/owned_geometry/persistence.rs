use super::*;
pub(super) fn refit(ctx: &Context, native: &Value, ready: &Value) -> Result<()> {
    need(
        ready["persistenceSupported"] == true,
        format!("Owned native capability missing: {ready}"),
    )?;
    let completed = ready["completed"].as_i64().unwrap();
    ctx.checked(&format!(
        "[con_id={}] move container to output HEADLESS-2",
        native["id"]
    ))?;
    wait("output refit", || {
        let value = ui(ctx)?;
        Ok((value["screen"] == "HEADLESS-2"
            && value["completed"].as_i64().is_some_and(|n| n > completed)
            && value["busy"] == false)
            .then_some(()))
    })?;
    ctx.checked(&format!(
        "[con_id={}] resize set width 650 px height 433 px, move absolute position 1400 px 110 px",
        native["id"]
    ))?;
    Ok(())
}
pub(super) fn drag(ctx: &mut Context, title: &str, pid: u32) -> Result<()> {
    let row = node(ctx, title, pid)?.ok_or("Owned native window disappeared")?;
    let rect = &row["rect"];
    let x = rect["x"].as_i64().ok_or("No native x")? + 200;
    let y = rect["y"].as_i64().ok_or("No native y")?
        - row["deco_rect"]["height"].as_i64().unwrap_or(0)
        + 16;
    ctx.move_pointer((x as f64, y as f64))?;
    ctx.press()?;
    ctx.move_pointer(((x + 60) as f64, (y + 40) as f64))?;
    ctx.release()?;
    Ok(())
}
pub(super) fn retire(
    ctx: &mut Context,
    title: &str,
    pid: u32,
    key: &str,
    index: usize,
) -> Result<Value> {
    let saved = wait("committed owned placement", || {
        Ok(placement(ctx, key)?.filter(|record| {
            record["output"] == "HEADLESS-2" && record["width"].as_i64().is_some_and(|n| n > 0)
        }))
    })?;
    ctx.children[index].stop(libc::SIGTERM)?;
    wait("retired native container", || {
        Ok(node(ctx, title, pid)?.is_none().then_some(()))
    })?;
    Ok(saved)
}
pub(super) fn restore(ctx: &mut Context, pid: u32, kind: &str, native: &Value) -> Result<usize> {
    let (next, new_native, state) = open(ctx, kind)?;
    need(
        ctx.children[next].0.id() != pid && new_native["id"] != native["id"],
        "Reopened singleton retained stale native identity",
    )?;
    need(
        state["screen"] == "HEADLESS-2" && state["persistenceSupported"] == true,
        format!("Cross-process placement was not restored: {state}"),
    )?;
    Ok(next)
}
pub(super) fn reject_stale(
    ctx: &Context,
    native: &Value,
    title: &str,
    key: &str,
    saved: &Value,
    next: usize,
) -> Result<()> {
    let stale = Command::new("lumen-window-geometry")
        .args([
            "--app",
            "org.quickshell",
            "--title",
            title,
            "--container",
            &native["id"].to_string(),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        !stale.status.success() && String::from_utf8_lossy(&stale.stdout).contains("unavailable"),
        "Retired native container was not rejected",
    )?;
    need(
        node(ctx, title, ctx.children[next].0.id())?.is_some()
            && placement(ctx, key)? == Some(saved.clone()),
        "Stale container probe changed the replacement window or record",
    )?;
    Ok(())
}
pub(super) fn shrink(ctx: &mut Context, key: &str, saved: &Value, next: usize) -> Result<()> {
    ctx.checked("output HEADLESS-2 resolution 700x520")?;
    wait("shrunk output refit", || {
        let value = ui(ctx)?;
        Ok((value["width"].as_i64().is_some_and(|n| n <= 700)
            && value["height"].as_i64().is_some_and(|n| n <= 520)
            && value["busy"] == false)
            .then_some(()))
    })?;
    need(
        placement(ctx, key)? == Some(saved.clone()),
        "Shrinking output overwrote preferred placement",
    )?;
    ctx.children[next].stop(libc::SIGTERM)?;
    Ok(())
}
pub(super) fn fallback(ctx: &mut Context, key: &str, saved: &Value, kind: &str) -> Result<()> {
    ctx.checked("output HEADLESS-2 disable; focus output HEADLESS-1")?;
    let (fallback_index, fallback_native, fallback_state) = open(ctx, kind)?;
    need(
        fallback_state["screen"] == "HEADLESS-1" && placement(ctx, key)? == Some(saved.clone()),
        "Missing output did not retain a reachable fallback and preferred placement",
    )?;
    let rect = &fallback_native["rect"];
    need(
        rect["x"]
            .as_i64()
            .is_some_and(|x| x >= 0 && x + rect["width"].as_i64().unwrap_or(0) <= 1280),
        "Fallback placement is outside connected output",
    )?;
    ctx.children[fallback_index].stop(libc::SIGTERM)?;
    Ok(())
}
pub(super) fn reject_invalid(ctx: &Context, title: &str, key: &str, saved: Value) -> Result<()> {
    let invalid = Command::new("lumen-window-geometry")
        .args([
            "--watch",
            "--owner-key",
            "files.1",
            "--app",
            "org.quickshell",
            "--title",
            title,
        ])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    need(
        !invalid.status.success()
            && String::from_utf8_lossy(&invalid.stdout)
                .contains("Unsupported owned geometry registration")
            && placement(ctx, key)? == Some(saved),
        "Unsupported owner registration changed private state",
    )?;
    Ok(())
}
