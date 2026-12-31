use super::*;
fn open(ctx: &Context, palette: &Value) -> Result<()> {
    ctx.ipc("showConsumer", &["Files"])?;
    wait("Files rows and text scale", || {
        let row = state(ctx, "Files")?;
        Ok((row["active"] == true
            && row["textScale"] == 1.5
            && row["rows"].as_array().is_some_and(|v| v.len() == 2)
            && row["configuredFamily"] == palette["font"]
            && row["resolvedFamily"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
            && (ctx.opt.font_config.is_none() || row["resolvedFamily"] == palette["font"]))
            .then_some(()))
    })?;
    Ok(())
}
fn focus_search(ctx: &Context, mode: &str) -> Result<()> {
    ctx.ipc("focusContent", &["Files"])?;
    save(
        &ctx.opt.output.join(format!("{mode}-before-key.json")),
        &state(ctx, "Files")?,
    )?;
    save(
        &ctx.opt.output.join(format!("{mode}-before-tree.json")),
        &ctx.tree()?,
    )?;
    ctx.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
    save(
        &ctx.opt.output.join(format!("{mode}-after-key.json")),
        &state(ctx, "Files")?,
    )?;
    save(
        &ctx.opt.output.join(format!("{mode}-after-tree.json")),
        &ctx.tree()?,
    )?;
    wait("physical Files search focus", || {
        Ok((state(ctx, "Files")?["search"]["focused"] == true).then_some(()))
    })?;
    Ok(())
}
fn filter(ctx: &Context) -> Result<()> {
    ctx.key(&["ordinary"])?;
    wait("physical Files filter", || {
        let row = state(ctx, "Files")?;
        Ok((row["search"]["text"] == "ordinary"
            && row["rows"] == json!(["An ordinary document.txt"]))
        .then_some(()))
    })?;
    Ok(())
}
fn location(ctx: &Context, mode: &str) -> Result<()> {
    ctx.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
    save(
        &ctx.opt.output.join(format!("{mode}-location-key.json")),
        &state(ctx, "Files")?,
    )?;
    wait("Files location entry", || {
        let row = state(ctx, "Files")?;
        Ok((row["entry"].is_object() || row["editorOpen"] == true).then_some(()))
    })?;
    ctx.key(&["-k", "Escape"])?;
    wait("Files location cancellation", || {
        Ok((state(ctx, "Files")?["editorOpen"] == false).then_some(()))
    })?;
    Ok(())
}
pub(super) fn check(ctx: &Context, palette: &Value, mode: &str) -> Result<Value> {
    open(ctx, palette)?;
    constrain(ctx, "Files")?;
    focus_search(ctx, mode)?;
    filter(ctx)?;
    location(ctx, mode)?;
    ctx.picture(&format!("typography-{mode}-files.png"))?;
    Ok(
        json!({"mode":mode,"consumer":"Files","state":state(ctx,"Files")?,"physicalInput":["search","filter","location",
                    "cancel"]}),
    )
}
