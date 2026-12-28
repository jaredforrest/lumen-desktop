use super::*;
pub(super) fn legacy_docks(ctx: &Context) -> Result<()> {
    let initial = wait_ui(ctx, "legacy Dock fallback", |value| {
        value["accepted"]["nativeSupported"] == false
            && visible_names(value) == ["HEADLESS-1", "HEADLESS-2"]
    })?;
    need(
        initial["policy"]["applied"] == false && initial["policy"]["available"] == false,
        "Legacy fallback claimed native authority",
    )?;
    keyboard(ctx, "HEADLESS-2")?;
    ctx.ipc("terminate", &[])?;
    wait_ui(ctx, "legacy observer restart", |value| {
        value["accepted"]["nativeSupported"] == false
            && visible_names(value) == ["HEADLESS-1", "HEADLESS-2"]
    })?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"legacy":true,
            "checks":["Legacy compositor projects unapplied independent routing",
                "Observer death retains both connected Docks"]}),
    )?;
    Ok(())
}
pub(super) fn prefer_secondary(ctx: &Context, settings: &Path) -> Result<()> {
    wait_ui(ctx, "initial coupled main Dock", |value| {
        value["policy"]["applied"] == true && visible_names(value) == ["HEADLESS-1"]
    })?;
    save(
        &settings,
        &json!({"spaces":{"separateDisplays":false,
        "primaryDisplay":{"kind":"connector","name":"HEADLESS-2"}}}),
    )?;
    let pending = wait_ui(ctx, "new preference pending native registration", |value| {
        value["policy"]["applied"] == false
            && value["policy"]["primaryDisplay"]["name"] == "HEADLESS-2"
    })?;
    need(
        visible_names(&pending) == ["HEADLESS-1"],
        "Pending preference changed Dock routing",
    )?;
    need(
        spaces(ctx)?["displaySpaces"]["applied"] == true,
        "Native preferred main registration failed",
    )?;
    wait_ui(ctx, "confirmed preferred main Dock", |value| {
        value["policy"]["applied"] == true && visible_names(value) == ["HEADLESS-2"]
    })?;
    keyboard(ctx, "HEADLESS-2")?;
    Ok(())
}
pub(super) fn expire(ctx: &Context, settings: &Path) -> Result<()> {
    save(&settings, &json!({"spaces":{"separateDisplays":false}}))?;
    need(
        spaces(ctx)?["displaySpaces"]["applied"] == true,
        "Automatic main registration failed",
    )?;
    wait_ui(ctx, "automatic main Dock", |value| {
        value["policy"]["applied"] == true && visible_names(value) == ["HEADLESS-1"]
    })?;
    ctx.ipc("pause", &[])?;
    let expired = wait_ui(ctx, "expired observer authority", |value| {
        value["policy"]["applied"] == false
    })?;
    need(
        visible_names(&expired) == ["HEADLESS-1"],
        "Expired observer lost retained Dock routing",
    )?;
    keyboard(ctx, "HEADLESS-1")?;
    Ok(())
}
pub(super) fn reconnect(ctx: &Context) -> Result<()> {
    ctx.checked("output HEADLESS-1 disable")?;
    wait_ui(ctx, "connected Dock fallback", |value| {
        visible_names(value) == ["HEADLESS-2"]
    })?;
    keyboard(ctx, "HEADLESS-2")?;
    ctx.checked("output HEADLESS-1 enable")?;
    wait_ui(ctx, "reconnected main Dock", |value| {
        visible_names(value) == ["HEADLESS-1"]
    })?;
    need(
        spaces(ctx)?["displaySpaces"]["applied"] == true,
        "Topology recovery did not register",
    )?;
    Ok(())
}
pub(super) fn restart(ctx: &Context) -> Result<()> {
    let generation = ctx.tree()?["display_spaces"]["generation"].clone();
    ctx.ipc("resume", &[])?;
    wait_ui(ctx, "observer resumed at current generation", |value| {
        value["policy"]["applied"] == true && value["policy"]["generation"] == generation
    })?;
    ctx.ipc("terminate", &[])?;
    wait_ui(ctx, "observer stopped", |value| {
        value["policy"]["applied"] == false
    })?;
    wait_ui(ctx, "observer restarted", |value| {
        value["policy"]["applied"] == true && visible_names(value) == ["HEADLESS-1"]
    })?;
    Ok(())
}
