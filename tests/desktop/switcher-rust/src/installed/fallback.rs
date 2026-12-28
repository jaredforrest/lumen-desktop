use super::*;
pub(super) fn run(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    cancel(ctx, shell, identities, results)?;
    legitimate(ctx, shell, identities, results)?;
    destroy(ctx, shell, identities, results)?;
    replace(ctx, shell, identities, results)?;
    minimize(ctx, shell, identities, results)?;
    Ok(())
}
fn cancel(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    audit(ctx, shell, "suppressActivation", &["true"])?;
    focus(ctx, shell, "A1")?;
    audit(ctx, shell, "focusCaptured", &["A2"])?;
    focus(ctx, shell, "C")?;
    pause(300);
    ensure(
        focused(ctx, identities)?.as_deref() == Some("C"),
        "Delayed fallback overrode newer focus",
    )?;
    results.insert("fallbackCancelled".into(), status(ctx, shell)?);
    Ok(())
}
fn legitimate(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    audit(ctx, shell, "focusCaptured", &["A2"])?;
    wait("legitimate fallback A2", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("A2")).then_some(()))
    })?;
    results.insert("fallbackLegitimate".into(), status(ctx, shell)?);
    Ok(())
}
fn destroy(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    audit(ctx, shell, "focusCaptured", &["A3"])?;
    kill_window(ctx, "A3")?;
    focus(ctx, shell, "C")?;
    pause(300);
    ensure(
        focused(ctx, identities)?.as_deref() == Some("C"),
        "Destroyed target stole focus",
    )?;
    results.insert("fallbackDestroyed".into(), status(ctx, shell)?);
    Ok(())
}
fn replace(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    audit(ctx, shell, "focusCaptured", &["A2"])?;
    kill_window(ctx, "A2")?;
    app(ctx, shell, identities, "A2replacement", "lumen-fixture-a")?;
    focus(ctx, shell, "C")?;
    pause(300);
    ensure(
        focused(ctx, identities)?.as_deref() == Some("C"),
        "Replacement target stole focus",
    )?;
    results.insert("fallbackReplacement".into(), status(ctx, shell)?);
    Ok(())
}
fn minimize(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    audit(ctx, shell, "suppressActivation", &["false"])?;
    let node = ctx.find("A2replacement")?.ok_or("Replacement missing")?;
    ctx.named(
        "swaymsg",
        &[
            &format!("[con_id={}]", node["id"]),
            "lumen_window",
            "minimize",
        ],
    )?;
    wait("replacement minimized", || {
        Ok((ctx
            .find("A2replacement")?
            .is_some_and(|n| n["lumen_state"]["minimised"] == true))
        .then_some(()))
    })?;
    focus(ctx, shell, "A1")?;
    ctx.keys(&["-M", "logo", "-k", "grave", "-m", "logo"])?;
    wait("cycle restores minimized", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("A2replacement")).then_some(()))
    })?;
    ensure(
        ctx.find("A2replacement")?
            .is_some_and(|n| n["lumen_state"]["minimised"] == false),
        "Cycle left window minimized",
    )?;
    results.insert("minimizedCycle".into(), status(ctx, shell)?);
    Ok(())
}
