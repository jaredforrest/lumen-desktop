use super::*;

pub(super) fn capture_source(
    ctx: &mut Context,
    id: &Value,
    original_source: Value,
) -> Result<(Vec<u8>, Value)> {
    ctx.captured[1] = original_source;
    ctx.ipc("open", &[&id.to_string()])?;
    ready(ctx)?;
    let (_, _, _, old) = capture(ctx, id, "2")?;
    let before_replacement_commits = ctx.ui()?["drag"]["commits"].clone();
    crate::desktop_card::begin(ctx, id)?;
    Ok((old, before_replacement_commits))
}

pub(super) fn replace(ctx: &mut Context, id: &Value, client: usize) -> Result<()> {
    ctx.write(client, "close-second\n")?;
    wait("captured native source closed", || {
        Ok(ctx.window(1)?.is_none().then_some(()))
    })?;
    ctx.write(client, "reopen-second\n")?;
    ctx.captured[1] = wait("same-process same-application replacement", || {
        ctx.window(1)
    })?;
    ensure(
        ctx.captured[1]["id"] != *id && ctx.captured[1]["pid"] == ctx.captured[0]["pid"],
        "Replacement identity precondition failed",
    )?;
    stable(ctx)?;
    Ok(())
}

pub(super) fn release(ctx: &mut Context, destination: &Value) -> Result<Value> {
    let replacement_before_release = frame(ctx, &ctx.captured[1]["id"])?;
    drop_on(ctx, destination)?;
    wait(
        "retired card source cannot transfer its replacement",
        || {
            let ui = ctx.ui()?;
            Ok((ui["drag"]["active"] == false && ui["drag"]["busy"] == false).then_some(()))
        },
    )?;
    Ok(replacement_before_release)
}

pub(super) fn verify(
    ctx: &mut Context,
    old: &[u8],
    before_replacement_commits: &Value,
    replacement_before_release: &Value,
) -> Result<()> {
    let replacement_ui = ctx.ui()?;
    ensure(
        replacement_ui["drag"]["commits"] == *before_replacement_commits
            && replacement_ui["visible"] == true
            && frame(ctx, &ctx.captured[1]["id"])? == *replacement_before_release,
        "Retired card source moved or activated its replacement",
    )?;
    save(
        &ctx.opt.output.join("card-retired-source.json"),
        &json!({"beforeRelease":replacement_before_release,"afterRelease":frame(ctx,&ctx.captured[1]["id"])?,
                "ui":replacement_ui}),
    )?;
    command(ctx, old, false, "closed-replaced-source")?;
    Ok(())
}

pub(super) fn activate(ctx: &mut Context) -> Result<Value> {
    let replacement = ctx.captured[1]["id"].clone();
    ctx.ipc("open", &[&replacement.to_string()])?;
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    ready(ctx)?;
    crate::desktop_card::click_activate(ctx, &replacement)?;
    Ok(replacement)
}

pub(super) fn disconnect(ctx: &mut Context, replacement: &Value) -> Result<()> {
    let (_, _, _, destination_gone) = capture(ctx, replacement, "3")?;
    ctx.sway("output HEADLESS-2 disable", true)?;
    command(ctx, &destination_gone, false, "destination-output-gone")?;
    Ok(())
}
