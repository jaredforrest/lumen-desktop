use super::*;
pub(super) fn run(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    remove(ctx, shell, identities, results)?;
    replace(ctx, shell, identities, results)?;
    minimize(ctx)?;
    restore(ctx, shell, identities, results)?;
    Ok(())
}
fn remove(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    for title in ["C", "B", "A1"] {
        focus(ctx, shell, title)?;
    }
    let (proc, commits, offset) = held(ctx, shell, false, 1)?;
    native_selection(
        &preview(ctx, shell, identities, commits, offset)?,
        identities,
        "B",
    )?;
    kill_window(ctx, "B")?;
    proc.release()?;
    wait("removed app cancels", || {
        Ok((status(ctx, shell)?["picker"]["phase"] == "cancelled").then_some(()))
    })?;
    wait("removed app restores A1", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("A1")).then_some(()))
    })?;
    results.insert("destroyed".into(), status(ctx, shell)?);
    Ok(())
}
fn replace(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    app(ctx, shell, identities, "B2", "lumen-fixture-b")?;
    for title in ["C", "B2", "A1"] {
        focus(ctx, shell, title)?;
    }
    let (mut proc, commits, offset) = held(ctx, shell, false, 1)?;
    native_selection(
        &preview(ctx, shell, identities, commits, offset)?,
        identities,
        "B2",
    )?;
    kill_window(ctx, "B2")?;
    app(ctx, shell, identities, "B3", "lumen-fixture-b")?;
    verify_held(ctx, shell, identities, commits, &mut proc)?;
    proc.release()?;
    verify_refusal(ctx, shell, identities, commits)?;
    results.insert("replacementRefused".into(), status(ctx, shell)?);
    Ok(())
}
fn minimize(ctx: &Context) -> Result<()> {
    let node = ctx.find("B3")?.ok_or("B3 missing")?;
    ctx.named(
        "swaymsg",
        &[
            &format!("[con_id={}]", node["id"]),
            "lumen_window",
            "minimize",
        ],
    )?;
    wait("B3 minimized", || {
        Ok(ctx
            .find("B3")?
            .filter(|n| n["lumen_state"]["minimised"] == true)
            .map(|_| ()))
    })?;
    Ok(())
}
fn restore(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    for title in ["C", "A1"] {
        focus(ctx, shell, title)?;
    }
    let (mut proc, commits, offset) = held(ctx, shell, false, 1)?;
    let previewed = preview(ctx, shell, identities, commits, offset)?;
    ensure(
        previewed["picker"]["key"] == "lumen-fixture-c",
        "Minimized preview start wrong",
    )?;
    proc.key(15)?;
    wait("minimized app selection", || {
        Ok((status(ctx, shell)?["picker"]["key"] == "lumen-fixture-b").then_some(()))
    })?;
    native_selection(&status(ctx, shell)?, identities, "B3")?;
    ensure(
        status(ctx, shell)?["picker"]["commits"] == commits,
        "Minimized preview committed early",
    )?;
    proc.release()?;
    verify_restored(ctx, identities)?;
    results.insert("minimizedApp".into(), status(ctx, shell)?);
    Ok(())
}
fn verify_held(
    ctx: &Context,
    shell: u32,
    identities: &Identities,
    commits: i64,
    proc: &mut held_keyboard::Held,
) -> Result<()> {
    // Mapping B3 can focus it independently of the switcher. Restore the
    // captured source beneath the overlay so a stale replacement dispatch
    // cannot masquerade as successful refusal.
    ctx.focus("A1")?;
    proc.assert_held()?;
    let held_state = status(ctx, shell)?;
    ensure(
        held_state["picker"]["visible"] == true
            && held_state["picker"]["phase"] == "preview"
            && held_state["picker"]["commits"] == commits,
        "Replacement setup outlived the physical held preview",
    )?;
    native_selection(&held_state, identities, "B2")?;
    save(
        &ctx.opt.output.join("replacement-still-held.json"),
        &held_state,
    )?;
    Ok(())
}
fn verify_restored(ctx: &Context, identities: &Identities) -> Result<()> {
    wait("restore minimized B3", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("B3")).then_some(()))
    })?;
    ensure(
        ctx.find("B3")?
            .is_some_and(|n| n["lumen_state"]["minimised"] == false),
        "Minimized app stayed minimized",
    )?;
    Ok(())
}
fn verify_refusal(ctx: &Context, shell: u32, identities: &Identities, commits: i64) -> Result<()> {
    wait("same-app replacement refused", || {
        let state = status(ctx, shell)?;
        Ok((state["picker"]["phase"] == "cancelled"
            && state["picker"]["commits"] == commits
            && focused(ctx, identities)?.as_deref() == Some("A1"))
        .then_some(()))
    })?;
    Ok(())
}
