use super::*;
fn hold(ctx: &mut Context, o: &Offer) -> Result<Value> {
    start_offer(ctx, &o.peer, &o.dock, &o.id, &o.uris, "accept", true)?;
    ctx.release()?;
    wait("first drop held in helper", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 1
            && state(ctx, &o.dock, "dockOffer")?["busy"] == true
            && o.gate_record.exists())
        .then_some(()))
    })?;
    let first_command = state(ctx, &o.dock, "dockOffer")?["command"].clone();
    need(
        state(ctx, &o.peer, "offerPeer")?["action"] == 1 && records(&o.opened)?.is_empty(),
        "First busy offer did not remain captured",
    )?;
    Ok(first_command)
}
fn refuse(ctx: &mut Context, o: &Offer, first_command: Value) -> Result<()> {
    let later = o.docs.join("Later.txt");
    fs::write(&later, "later unaccepted offer")?;
    start_offer(
        ctx,
        &o.peer,
        &o.dock,
        &o.id,
        &[uri(&o.beta)?, uri(&later)?],
        "accept",
        false,
    )?;
    ctx.release()?;
    wait("second busy drop refused", || {
        Ok((state(ctx, &o.peer, "offerPeer")?["finished"] == 2).then_some(()))
    })?;
    let observed = json!({"peer":state(ctx,&o.peer,"offerPeer")?,"ui":state(ctx,&o.dock,"dockOffer")?,
            "gate":load(&o.gate_record)?,"launches":records(&o.opened)?});
    save(&ctx.opt.output.join("busy-observed.json"), &observed)?;
    need(
        observed["peer"]["action"] == 0
            && observed["ui"]["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            && observed["ui"]["command"] == first_command
            && records(&o.opened)?.is_empty(),
        "Busy native drop was queued or accepted",
    )?;
    ctx.picture("busy-refused.png")?;
    Ok(())
}
fn release(ctx: &mut Context, o: &Offer) -> Result<()> {
    fs::write(&o.gate, "")?;
    wait("first helper released", || {
        Ok(
            (state(ctx, &o.dock, "dockOffer")?["busy"] == false && records(&o.opened)?.len() == 1)
                .then_some(()),
        )
    })?;
    let launched = records(&o.opened)?;
    need(
        launched[0].as_array().is_some_and(|rows| {
            rows.iter()
                .map(|row| row["uri"].as_str().unwrap_or(""))
                .eq(o.uris.iter().map(String::as_str))
        }),
        "Released helper launched wrong offer",
    )?;
    Ok(())
}
pub(super) fn check(ctx: &mut Context, o: &Offer) -> Result<Vec<&'static str>> {
    let mut checks = Vec::new();
    let first_command = hold(ctx, o)?;
    refuse(ctx, o, first_command)?;
    checks.push("Busy native offer refuses second drop without queuing or replacing helper");
    release(ctx, o)?;
    checks.push("Released owned helper dispatches captured original offer once");
    Ok(checks)
}
