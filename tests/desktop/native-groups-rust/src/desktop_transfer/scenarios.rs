use super::*;

pub(super) fn overview(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
) -> Result<(Value, Value)> {
    overview::prepare(ctx)?;

    let destination = overview::open(ctx, id)?;

    let initial = overview::cancel(ctx, id)?;

    checks.push("Actual native drag preview/Escape changes no source frame, placement, identity or commit count");
    overview::cancel_cards(ctx, checks, id)?;

    let focused_before = overview::drop(ctx, id, &destination)?;

    overview::committed(ctx, id)?;

    overview::verify_target(ctx, id, &initial, &focused_before)?;

    checks.push("Physical production Overview card→desktop tile native drop commits once, preserves exact \
        document/frame, and retains Overview focus without activating destination");
    Ok((destination, initial))
}

pub(super) fn stale(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
) -> Result<(Value, i64, i64)> {
    let (source, wire) = stale::malformed(ctx, id)?;

    checks.push("Actual native parser rejects truncated/trailing/unknown version, invalid UTF-8/NUL, \
        just-over-limit and unsafe integer packets with full native state unchanged");
    let absent = stale::absent(ctx, id)?;

    stale::recreated(ctx, &absent)?;

    checks.push("Refused empty-slot packet leaves no phantom desktop; real create/destroy ABA advances the \
        captured native allocation serial and rejects the retired absence witness");
    let (old_width, old_height) = stale::resize(ctx, id, &source, &wire)?;

    Ok((source, old_width, old_height))
}

pub(super) fn family(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
) -> Result<usize> {
    let (client, child_id) = family::reparent(ctx, id)?;

    family::resize_child(ctx, id, &child_id)?;

    for tiled in [false, true] {
        if tiled {
            family::tile(ctx, id, &child_id)?;
        }
        let phase = if tiled { "tiled" } else { "floating" };
        for target in ["1", "3", "2"] {
            let (root_before, child_before, root_after, child_after) =
                family::move_to(ctx, target, phase, id, &child_id)?;

            family::roles(
                tiled,
                target,
                &root_before,
                &child_before,
                &root_after,
                &child_after,
            )?;

            family::offsets(&root_before, &child_before, &root_after, &child_after)?;

            family::identity(
                ctx,
                target,
                phase,
                id,
                &root_before,
                &child_before,
                &root_after,
                &child_after,
            )?;
        }
    }
    checks.push("Ordinary floating and tiled roots carry nonmodal floating descendants within and across \
        outputs, preserving exact live identities, ownership, child sizes/offsets and Overview focus; \
        floating root sizes remain unchanged and stale descendant geometry refuses before mutation");
    Ok(client)
}

pub(super) fn modal(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
    source: &Value,
    old_width: i64,
    old_height: i64,
    client: usize,
) -> Result<()> {
    modal::restore(ctx, id, source, old_width, old_height, client)?;

    modal::reject(ctx, id, client)?;

    modal::detach(ctx, client)?;

    crate::desktop_fullscreen::run(ctx, id)?;
    checks.push("Actual non-view fullscreen source ancestors and destination splits refuse fresh \
        current-frame packets with the entire native tree unchanged; ordinary transfer remains available \
        after leaving fullscreen");
    Ok(())
}

pub(super) fn groups(ctx: &mut Context, checks: &mut Vec<&'static str>, id: &Value) -> Result<()> {
    let (source, dest, wire, source_group) = groups::enable(ctx, id)?;

    let (peer_before, source_before) = groups::move_group(ctx, id, &source_group)?;

    groups::verify(ctx, id, &source_group, &peer_before, &source_before)?;

    groups::reject_hidden(ctx, id, &source, &dest)?;

    groups::minimize(ctx, id, &wire)?;

    checks.push("Actual source resize, newly attached modal, stale group membership, group-hidden source \
        and minimization refuse; fresh-digest role forgeries cannot bypass native family/group preflight");
    checks.push("Visible grouped root moves independently through native reconciliation, preserving its old \
        partner's exact state/group, destination selection, source frame/identity and Overview focus");
    Ok(())
}

pub(super) fn replacement(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
    destination: &Value,
    client: usize,
    original_source: Value,
) -> Result<()> {
    let (old, before_replacement_commits) = replace::capture_source(ctx, id, original_source)?;

    replace::replace(ctx, id, client)?;

    let replacement_before_release = replace::release(ctx, destination)?;

    replace::verify(
        ctx,
        &old,
        &before_replacement_commits,
        &replacement_before_release,
    )?;

    checks.push("Closed source and same-process/same-application replacement cannot inherit a captured transfer");
    let replacement = replace::activate(ctx)?;

    checks.push(
        "Ordinary card click retains existing exact-window activation and does not turn into a desktop transfer");
    replace::disconnect(ctx, &replacement)?;

    checks.push("Destination output loss retires the captured target without moving the live replacement or \
        mutating the post-disconnect native state");
    Ok(())
}
