use super::*;
pub(super) fn migrate(ctx: &mut Context, first: &Value) -> Result<()> {
    assign(ctx, first, "all", None)?;
    await_projection(ctx, first, true, true)?;
    ctx.checked(&format!(
        "[con_id={}] move container to output HEADLESS-2",
        first["id"]
    ))?;
    wait("migrated native origin", || {
        Ok(
            (projection(ctx, &first["id"], true, true)?["origin_output"]["name"] == "HEADLESS-2")
                .then_some(()),
        )
    })?;
    Ok(())
}
pub(super) fn fallback(ctx: &mut Context, first: &Value) -> Result<()> {
    ctx.checked("output HEADLESS-2 disable")?;
    wait("native fallback output", || {
        Ok(
            (projection(ctx, &first["id"], true, true)?["origin_output"]["name"] == "HEADLESS-1")
                .then_some(()),
        )
    })?;
    ctx.checked("output HEADLESS-2 enable")?;
    wait("reconnected output", || {
        Ok(ctx.status()?["outputs"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|r| r["name"] == "HEADLESS-2"))
            .then_some(()))
    })?;
    await_projection(ctx, first, true, true)?;
    Ok(())
}
pub(super) fn addition(ctx: &mut Context) -> Result<()> {
    ctx.checked("create_output")?;
    wait("third output", || {
        Ok(ctx.status()?["outputs"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|r| r["name"] == "HEADLESS-3"))
            .then_some(()))
    })?;
    need(
        ctx.app("membership-editor")?.len() == 5,
        "Output lifecycle cloned native windows",
    )?;
    Ok(())
}
pub(super) fn processes(
    ctx: &mut Context,
    first: Value,
    preexisting: Value,
    third: Value,
    fourth: Value,
    restarted_watch: usize,
    fresh: Value,
) -> Result<()> {
    for node in [&first, &preexisting, &third, &fourth, &fresh] {
        need(
            native_id(ctx, &node["id"])?["pid"] == node["pid"]
                && unsafe { libc::kill(number(&node["pid"])? as i32, 0) } == 0,
            "Window identity/process changed",
        )?;
    }
    need(
        ctx.children[restarted_watch].0.try_wait()?.is_none(),
        "Restarted membership watcher exited during native lifecycle reconciliation",
    )?;
    Ok(())
}
pub(super) fn logs(ctx: &mut Context) -> Result<()> {
    save(&ctx.opt.output.join("final-tree.json"), &ctx.tree()?)?;
    for entry in fs::read_dir(&ctx.opt.output)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "log") {
            let content = fs::read_to_string(&path)?;
            need(
                ![
                    "ResourceWarning",
                    "Exception ignored",
                    "Binding loop",
                    "ReferenceError",
                    "TypeError",
                ]
                .iter()
                .any(|marker| content.contains(marker)),
                format!("Fixture log problem in {}", path.display()),
            )?;
        }
    }
    Ok(())
}
