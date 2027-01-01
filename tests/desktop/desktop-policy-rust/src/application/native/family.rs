use super::*;
pub(super) fn launch(ctx: &mut Context) -> Result<(usize, Value, Value, Value, Value)> {
    let client = path(
        ctx.opt
            .client
            .as_ref()
            .ok_or("Missing relationship client")?,
    );
    let relation = ctx.launch(&client, &[], "relationships.log", true)?;
    let owned = wait("owned utility", || {
        Ok(ctx.app("org.example.Utility")?.into_iter().next())
    })?;
    let parent_id = native_id(ctx, &owned["id"])?["lumen_relationships"]["parent"].clone();
    let parent = native_id(ctx, &parent_id)?;
    let owned_placement = placement(ctx, &owned)?;
    need(
        parent["pid"] == owned["pid"]
            && parent["app_id"] == "org.example.Editor"
            && projection(ctx, &parent_id, Projection::UNSUPPORTED)?["reason"]
                == "owned-family-pending"
            && projection(ctx, &owned["id"], Projection::UNSUPPORTED)?["reason"]
                == "owned-family-pending",
        "Expected exact unassigned other-application family owner",
    )?;
    Ok((relation, owned, parent_id, parent, owned_placement))
}
pub(super) fn assign_owned(
    ctx: &mut Context,
    owned: &Value,
    (parent_id, parent): (&Value, &Value),
    owned_placement: &Value,
) -> Result<Value> {
    assign(ctx, owned, "all", None)?;
    let pending = await_projection(ctx, owned, Projection::PENDING)?;
    save(
        &ctx.opt.output.join("owned-family-direct-intent.json"),
        &json!({"childBefore":owned,"childAfter":native_id(ctx,&owned["id"])?,"parentBefore":parent,
                "parentAfter":native_id(ctx,parent_id)?,"placementBefore":owned_placement,
                "placementAfter":placement(ctx,owned)?}),
    )?;
    Ok(pending)
}
pub(super) fn pending(
    ctx: &mut Context,
    owned: &Value,
    (parent_id, parent): (&Value, &Value),
    owned_placement: Value,
    pending: &Value,
) -> Result<()> {
    need(
        pending["reason"] == "owned-family-pending"
            && pending["projected"] == false
            && ctx.row(&owned["id"])?["allDesktopMembership"]["status"] == "pending"
            && projection(ctx, parent_id, Projection::UNSUPPORTED)?["reason"]
                == "owned-family-pending"
            && native_id(ctx, parent_id)?["pid"] == parent["pid"]
            && native_id(ctx, parent_id)?["foreign_toplevel_identifier"]
                == parent["foreign_toplevel_identifier"]
            && placement(ctx, owned)? == owned_placement,
        "Explicit utility intent inherited owner authority, projected an incomplete family or changed its origin",
    )?;
    Ok(())
}
pub(super) fn modal(
    ctx: &mut Context,
    relation: usize,
    owned: &Value,
    parent_id: Value,
) -> Result<()> {
    ctx.write(relation, "modal\n")?;
    wait("modal utility", || {
        Ok((native_id(ctx, &owned["id"])?["lumen_relationships"]["modal"] == true).then_some(()))
    })?;
    let modal = await_projection(ctx, owned, Projection::PENDING)?;
    need(
        modal["reason"] == "modal-owner-suspended"
            && projection(ctx, &parent_id, Projection::UNSUPPORTED)?["reason"]
                == "modal-owner-suspended",
        "Modal suspension lost the child's direct intent or granted owner intent",
    )?;
    save(
        &ctx.opt.output.join("owned-family-modal-suspension.json"),
        &json!({"child":native_id(ctx,&owned["id"])?,"parent":native_id(ctx,&parent_id)?}),
    )?;
    Ok(())
}
pub(super) fn detach(ctx: &mut Context, relation: usize, owned: Value) -> Result<()> {
    ctx.write(relation, "unmodal\n")?;
    wait("unmodal utility", || {
        Ok((native_id(ctx, &owned["id"])?["lumen_relationships"]["modal"] == false).then_some(()))
    })?;
    ctx.write(relation, "unparent\n")?;
    await_projection(ctx, &owned, Projection::ACTIVE)?;
    ctx.write(relation, "unparent-unknown\n")?;
    need(
        ctx.children[relation].0.wait()?.code() == Some(8),
        "Unknown relationship helper command accepted",
    )?;
    let relation_log = fs::read_to_string(ctx.opt.output.join("relationships.log"))?;
    need(
        relation_log.contains("unknown command") && !relation_log.contains("ack unparent-unknown"),
        "False unknown-command acknowledgement",
    )?;
    Ok(())
}
