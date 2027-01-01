use super::*;

pub(super) fn restore(
    ctx: &mut Context,
    id: &Value,
    source: &Value,
    (old_width, old_height): (i64, i64),
    client: usize,
) -> Result<()> {
    ctx.write(client, "unparent\n")?;
    wait(
        "ordinary family detached before modal boundary case",
        || {
            Ok(native_window(ctx, 2)?["lumen_relationships"]["parent"]
                .is_null()
                .then_some(()))
        },
    )?;
    ctx.sway(
        &format!(
            "[con_id={id}] floating enable; [con_id={id}] resize set width {old_width} px height \
        {old_height} px; [con_id={id}] move position {} px {} px; [con_id={id}] move container to \
        workspace 2",
            source["rect"][0], source["rect"][1]
        ),
        true,
    )?;
    wait(
        "independent floating root restored after tiled family proof",
        || {
            Ok((native_window(ctx, 1)?["floating"] == "user_on"
                && location(ctx, id)?["name"] == "2")
                .then_some(()))
        },
    )?;
    Ok(())
}

pub(super) fn reject(ctx: &mut Context, id: &Value, client: usize) -> Result<()> {
    let (_, source, dest, wire) = capture(ctx, id, "1")?;
    ctx.write(client, "reparent\n")?;
    wait("actual child reparent committed", || {
        Ok((native_window(ctx, 2)?["lumen_relationships"]["parent"] == *id).then_some(()))
    })?;
    ctx.write(client, "modal\n")?;
    wait("actual new modal belongs to captured root", || {
        Ok(
            (native_window(ctx, 2)?["lumen_relationships"]["parent"] == *id
                && native_window(ctx, 2)?["lumen_relationships"]["modal"] == true)
                .then_some(()),
        )
    })?;
    command(ctx, &wire, false, "new-modal-stale-packet")?;
    apply_role_refusal(ctx, &source, &dest, "new-modal-fresh-digest")?;
    Ok(())
}

pub(super) fn detach(ctx: &mut Context, client: usize) -> Result<()> {
    ctx.write(client, "unmodal\n")?;
    wait("actual modal flag cleared", || {
        Ok((native_window(ctx, 2)?["lumen_relationships"]["modal"] == false).then_some(()))
    })?;
    ctx.write(client, "unparent\n")?;
    wait("modal detached", || {
        Ok(native_window(ctx, 2)?["lumen_relationships"]["parent"]
            .is_null()
            .then_some(()))
    })?;
    Ok(())
}
