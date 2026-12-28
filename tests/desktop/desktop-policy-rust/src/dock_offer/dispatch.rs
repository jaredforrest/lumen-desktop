use super::*;
fn accept(ctx: &mut Context, o: &Offer) -> Result<()> {
    start_offer(ctx, &o.peer, &o.dock, &o.id, &o.uris, "accept", true)?;
    ctx.release()?;
    wait("accepted offer dispatched", || {
        let peer_state = state(ctx, &o.peer, "offerPeer")?;
        let dock_state = state(ctx, &o.dock, "dockOffer")?;
        save(
            &ctx.opt.output.join("last-offer.json"),
            &json!({"peer":peer_state,"dock":dock_state,"records":records(&o.opened)?}),
        )?;
        Ok((peer_state["finished"] == 1
            && dock_state["busy"] == false
            && (records(&o.opened)?.len() == 1
                || dock_state["error"].as_str().is_some_and(|s| !s.is_empty())))
        .then_some(()))
    })?;
    Ok(())
}
fn verify(ctx: &mut Context, o: &Offer) -> Result<()> {
    let row = state(ctx, &o.dock, "dockOffer")?;
    need(
        row["error"].as_str().unwrap_or("").is_empty() && records(&o.opened)?.len() == 1,
        "Accepted offer did not reach observer",
    )?;
    let launched = records(&o.opened)?;
    need(
        launched[0].as_array().is_some_and(|items| {
            items.len() == 2
                && items
                    .iter()
                    .zip([&o.alpha, &o.beta])
                    .all(|(item, path)| item["sha256"] == hash(path).unwrap_or_default())
        }),
        "Observer saw wrong offered bytes",
    )?;
    need(
        state(ctx, &o.peer, "offerPeer")?["action"] == 1,
        "Accepted offer action was not CopyAction",
    )?;
    Ok(())
}
fn mixed(ctx: &mut Context, o: &Offer) -> Result<()> {
    start_offer(
        ctx,
        &o.peer,
        &o.dock,
        &o.id,
        &[uri(&o.alpha)?, uri(&o.image)?],
        "accept",
        true,
    )?;
    ctx.release()?;
    wait("mixed MIME refusal", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 2
            && state(ctx, &o.dock, "dockOffer")?["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && state(ctx, &o.dock, "dockOffer")?["busy"] == false)
            .then_some(()))
    })?;
    need(
        records(&o.opened)?.len() == 1
            && state(ctx, &o.dock, "dockOffer")?["error"]
                .as_str()
                .unwrap_or("")
                .contains("every dropped file type"),
        "Mixed MIME offer partly launched",
    )?;
    Ok(())
}
fn incompatible(ctx: &mut Context, o: &Offer) -> Result<()> {
    start_offer(ctx, &o.peer, &o.dock, &o.id, &o.uris, "refuse", true)?;
    ctx.release()?;
    wait("incompatible receiver refusal", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 3
            && state(ctx, &o.dock, "dockOffer")?["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && state(ctx, &o.dock, "dockOffer")?["busy"] == false)
            .then_some(()))
    })?;
    need(
        records(&o.opened)?.len() == 1,
        "Incompatible receiver launched observer",
    )?;
    Ok(())
}
fn unavailable(ctx: &mut Context, o: &Offer) -> Result<()> {
    let unavailable = o.docs.join("Unavailable.txt");
    // Qt transfers open descriptors on enter. Remove the path before drop.
    fs::write(&unavailable, "transient file")?;
    start_offer(
        ctx,
        &o.peer,
        &o.dock,
        &o.id,
        &[uri(&o.alpha)?, uri(&unavailable)?],
        "accept",
        true,
    )?;
    fs::remove_file(&unavailable)?;
    ctx.release()?;
    verify_unavailable(ctx, o)
}
fn verify_unavailable(ctx: &Context, o: &Offer) -> Result<()> {
    wait("unavailable file refusal", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 4
            && state(ctx, &o.dock, "dockOffer")?["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && state(ctx, &o.dock, "dockOffer")?["busy"] == false)
            .then_some(()))
    })?;
    need(
        records(&o.opened)?.len() == 1
            && state(ctx, &o.dock, "dockOffer")?["error"]
                .as_str()
                .unwrap_or("")
                .contains("unavailable or unreadable"),
        "Missing file partially launched",
    )?;
    Ok(())
}
fn cancel(ctx: &mut Context, o: &Offer) -> Result<()> {
    let prior = state(ctx, &o.dock, "dockOffer")?;
    let drops = prior["events"]
        .as_array()
        .ok_or("No Dock events")?
        .iter()
        .filter(|row| row["kind"] == "drop")
        .count();
    escape(ctx, o)?;
    let after = state(ctx, &o.dock, "dockOffer")?;
    need(
        records(&o.opened)?.len() == 1
            && after["busy"] == false
            && after["command"] == prior["command"]
            && after["events"]
                .as_array()
                .ok_or("No Dock events")?
                .iter()
                .filter(|row| row["kind"] == "drop")
                .count()
                == drops,
        "Canceled offer dispatched helper",
    )?;
    Ok(())
}
pub(super) fn check(ctx: &mut Context, o: &Offer) -> Result<Vec<&'static str>> {
    let mut checks = Vec::new();
    accept(ctx, o)?;
    verify(ctx, o)?;
    checks.push("Separate Wayland URI offer reaches Dock/helper and exact private observer bytes");
    mixed(ctx, o)?;
    checks.push("Mixed compatible and incompatible MIME types refuse as a unit");
    incompatible(ctx, o)?;
    checks.push("Incompatible app does not fall back to another receiver");
    unavailable(ctx, o)?;
    checks.push("Unavailable local path refused before app launch");
    cancel(ctx, o)?;
    checks.push("Physical Escape cancels native offer without helper dispatch");
    Ok(checks)
}

fn escape(ctx: &mut Context, o: &Offer) -> Result<()> {
    start_offer(ctx, &o.peer, &o.dock, &o.id, &o.uris, "accept", true)?;
    ctx.key(&["-k", "Escape"])?;
    wait("Escape canceled native offer", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 5
            && state(ctx, &o.dock, "dockOffer")?["drops"]
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["contains"] == false)))
        .then_some(()))
    })?;
    ctx.release()?;
    Ok(())
}
