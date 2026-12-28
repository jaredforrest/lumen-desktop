use super::*;
pub(super) fn launch(ctx: &mut Context) -> Result<(usize, Value)> {
    let client = path(
        ctx.opt
            .client
            .as_ref()
            .ok_or("Missing native relationship client")?,
    );
    let relation = ctx.launch(&client, &[], "relationships.log", true)?;
    let owned = wait("owned utility", || {
        Ok(ctx.app("org.example.Utility")?.into_iter().next())
    })?;
    Ok((relation, owned))
}
pub(super) fn assign_owned(ctx: &mut Context, owned: &Value) -> Result<()> {
    assign(ctx, owned, "all", None)?;
    need(
        native_id(ctx, &owned["id"])?["sticky"] == false
            && ctx.row(&owned["id"])?["allDesktopMembership"]["reason"]
                .as_str()
                .unwrap_or("")
                .contains("Owned"),
        "Owned utility policy changed",
    )?;
    Ok(())
}
pub(super) fn modal(ctx: &mut Context, relation: usize, owned: &Value) -> Result<()> {
    ctx.write(relation, "modal\n")?;
    wait("modal utility", || {
        Ok((native_id(ctx, &owned["id"])?["lumen_relationships"]["modal"] == true).then_some(()))
    })?;
    need(
        native_id(ctx, &owned["id"])?["sticky"] == false,
        "Modal utility became sticky",
    )?;
    Ok(())
}
pub(super) fn detach(ctx: &mut Context, relation: usize, owned: &Value) -> Result<()> {
    ctx.write(relation, "unmodal\n")?;
    wait("unmodal utility", || {
        Ok((native_id(ctx, &owned["id"])?["lumen_relationships"]["modal"] == false).then_some(()))
    })?;
    ctx.write(relation, "unparent\n")?;
    wait("unparented sticky utility", || {
        Ok((native_id(ctx, &owned["id"])?["sticky"] == true).then_some(()))
    })?;
    save(
        &ctx.opt.output.join("unparented-window.json"),
        &native_id(ctx, &owned["id"])?,
    )?;
    Ok(())
}
pub(super) fn unknown(ctx: &mut Context, relation: usize) -> Result<()> {
    ctx.write(relation, "unparent-unknown\n")?;
    need(
        ctx.children[relation].0.wait()?.code() == Some(8),
        "Native helper accepted unknown command",
    )?;
    let relation_log = fs::read_to_string(ctx.opt.output.join("relationships.log"))?;
    need(
        relation_log.contains("unknown command") && !relation_log.contains("ack unparent-unknown"),
        "Native helper falsely acknowledged unknown command",
    )?;
    Ok(())
}
