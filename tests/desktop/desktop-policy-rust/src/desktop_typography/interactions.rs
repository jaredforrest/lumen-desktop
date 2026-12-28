use super::*;
pub(super) fn spatial(ctx: &mut Context) -> Result<Value> {
    click(ctx, &item(ctx, NAMES[2])?)?;
    wait("desktop pointer selection", || {
        Ok(
            (state(ctx)?["currentPath"] == path(&ctx.root.0.join("HOME/Desktop").join(NAMES[2])))
                .then_some(()),
        )
    })?;
    let before = state(ctx)?;
    ctx.key(&["-k", "Right"])?;
    ctx.key(&["-k", "Down"])?;
    wait("physical desktop spatial navigation", || {
        Ok(
            (state(ctx)?["currentPath"] == path(&ctx.root.0.join("HOME/Desktop").join(NAMES[1])))
                .then_some(()),
        )
    })?;
    Ok(json!({"case":"pointer-and-spatial-keyboard","before":before,"after":state(ctx)?}))
}
pub(super) fn failed_listing(ctx: &Context, baseline: &Value, desktop: &Path) -> Result<Value> {
    ctx.ipc("navigate", &[&path(&desktop.join("missing-folder"))])?;
    wait("failed desktop listing", || {
        Ok(
            (state(ctx)?["error"].as_str().is_some_and(|v| !v.is_empty())
                && state(ctx)?["listingCurrent"] == false)
                .then_some(()),
        )
    })?;
    need(
        state(ctx)?["layout"]["positions"] == baseline["layout"]["positions"],
        "Failed listing discarded desktop arrangement",
    )?;
    ctx.ipc("navigate", &[&path(&desktop)])?;
    wait("desktop listing recovery", || {
        Ok((state(ctx)?["listingComplete"] == true && state(ctx)?["count"] == 4).then_some(()))
    })?;
    Ok(json!({"case":"failed-list-retains-layout","state":state(ctx)?}))
}
pub(super) fn quick_look(ctx: &mut Context, desktop: &Path) -> Result<Value> {
    let target = item(ctx, NAMES[0])?;
    let rect = &target["caption"]["rect"];
    let background_clicks = state(ctx)?["backgroundClicks"].clone();
    let x = rect["x"].as_f64().ok_or("Missing caption x")? + 120.0;
    let y = rect["y"].as_f64().ok_or("Missing caption y")? + 10.0;
    ctx.move_pointer((x, y))?;
    ctx.press()?;
    ctx.release()?;
    wait("expanded desktop caption hit target", || {
        Ok((state(ctx)?["currentPath"] == path(&desktop.join(NAMES[0]))).then_some(()))
    })?;
    need(
        state(ctx)?["backgroundClicks"] == background_clicks,
        "Caption hit leaked to background",
    )?;
    ctx.key(&["-k", "space"])?;
    wait("captured desktop Quick Look", || {
        Ok((state(ctx)?["quickLooks"] == json!([path(&desktop.join(NAMES[0]))])).then_some(()))
    })?;
    Ok(json!({"case":"expanded-caption-mask-and-quicklook","state":state(ctx)?}))
}
pub(super) fn stack(ctx: &mut Context) -> Result<Value> {
    let stack = group(ctx)?;
    click(ctx, &stack)?;
    wait("desktop stack focus", || {
        Ok((state(ctx)?["currentKey"] == stack["key"]).then_some(()))
    })?;
    ctx.key(&["-k", "space"])?;
    wait("physical stack collapse", || {
        Ok((state(ctx)?["items"]
            .as_array()
            .is_some_and(|rows| rows.len() == 2))
        .then_some(()))
    })?;
    need(
        state(ctx)?["currentPath"] == "" && state(ctx)?["selected"] == json!([]),
        "Stack collapse triggered file action",
    )?;
    Ok(json!({"case":"stack-header-space-collapse","state":state(ctx)?}))
}
pub(super) fn restart(
    ctx: &mut Context,
    shell: usize,
    qml: &str,
    baseline: &Value,
) -> Result<Value> {
    ctx.ipc("group", &["none"])?;
    wait("desktop ungrouped", || {
        Ok(
            (state(ctx)?["count"] == 4 && state(ctx)?["layout"]["grouping"] == "none")
                .then_some(()),
        )
    })?;
    ctx.children[shell].stop(libc::SIGTERM)?;
    ctx.launch(
        "quickshell",
        &["-p", &qml],
        "desktop-typography-shell-restart.log",
        false,
    )?;
    wait("desktop fixture restart", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    wait("durable desktop arrangement after restart", || {
        Ok((state(ctx)?["listingComplete"] == true
            && state(ctx)?["count"] == 4
            && state(ctx)?["layout"]["positions"] == baseline["layout"]["positions"])
            .then_some(()))
    })?;
    Ok(json!({"case":"restart-retains-placement-identities","state":state(ctx)?}))
}
fn group(ctx: &Context) -> Result<Value> {
    ctx.ipc("group", &["kind"])?;
    wait("desktop kind stack", || {
        Ok((state(ctx)?["items"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["stack"] == true)))
        .then_some(()))
    })?;
    let stack = state(ctx)?["items"]
        .as_array()
        .ok_or("Missing stacked items")?
        .iter()
        .find(|row| row["stack"] == true && row["overflow"] == false)
        .cloned()
        .ok_or("Missing visible stack")?;
    Ok(stack)
}
