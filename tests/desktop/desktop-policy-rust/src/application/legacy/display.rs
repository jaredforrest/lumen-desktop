use super::*;
pub(super) fn migrate(ctx: &mut Context, first: &Value) -> Result<()> {
    assign(ctx, first, "all", None)?;
    wait("all five editors sticky", || {
        Ok(sticky(ctx, "membership-editor", 5)?.then_some(()))
    })?;
    ctx.checked(&format!(
        "[con_id={}] move container to output HEADLESS-2",
        first["id"]
    ))?;
    wait("migrated output", || {
        Ok((ctx.row(&first["id"])?["output"] == "HEADLESS-2").then_some(()))
    })?;
    need(
        native_id(ctx, &first["id"])?["sticky"] == true,
        "Migration removed stickiness",
    )?;
    Ok(())
}
pub(super) fn fallback(ctx: &mut Context, first: &Value) -> Result<()> {
    ctx.checked("output HEADLESS-2 disable")?;
    wait("disconnected output", || {
        Ok((ctx.row(&first["id"])?["output"] == "HEADLESS-1").then_some(()))
    })?;
    need(
        native_id(ctx, &first["id"])?["sticky"] == true,
        "Disconnect removed stickiness",
    )?;
    ctx.checked("output HEADLESS-2 enable")?;
    wait("reconnected output", || {
        Ok(ctx.status()?["outputs"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["name"] == "HEADLESS-2"))
            .then_some(()))
    })?;
    need(
        native_id(ctx, &first["id"])?["sticky"] == true,
        "Reconnect removed stickiness",
    )?;
    Ok(())
}
pub(super) fn addition(ctx: &mut Context) -> Result<()> {
    ctx.checked("create_output")?;
    wait("third output", || {
        Ok(ctx.status()?["outputs"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["name"] == "HEADLESS-3"))
            .then_some(()))
    })?;
    need(
        ctx.app("membership-editor")?.len() == 5,
        "Output change cloned editor windows",
    )?;
    Ok(())
}
pub(super) fn processes(
    first: Value,
    preexisting: Value,
    third: Value,
    fourth: Value,
    fresh: Value,
) -> Result<()> {
    for row in [&first, &preexisting, &third, &fourth, &fresh] {
        let pid = number(&row["pid"])?;
        need(
            unsafe { libc::kill(pid as i32, 0) } == 0,
            "Native editor process exited",
        )?;
    }
    Ok(())
}
pub(super) fn logs(ctx: &mut Context) -> Result<()> {
    save(&ctx.opt.output.join("final-tree.json"), &ctx.tree()?)?;
    for entry in fs::read_dir(&ctx.opt.output)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|v| v == "log") {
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
