use super::*;
pub(super) fn run(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    forward(ctx, shell, identities, results)?;
    reverse(ctx, shell, identities, results)?;
    cancel(ctx, shell, identities, results)?;
    cycle(ctx, shell, identities, results)?;
    Ok(())
}
fn forward(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    let (proc, commits, offset) = held(ctx, shell, false, 1)?;
    let previewed = preview(ctx, shell, identities, commits, offset)?;
    native_selection(&previewed, identities, "B")?;
    ensure(
        previewed["picker"]["key"] == "lumen-fixture-b",
        "Forward preview wrong app",
    )?;
    proc.release()?;
    let mut trace = vec![previewed];
    let forward = wait("forward release B", || {
        let state = status(ctx, shell)?;
        if trace.last() != Some(&state) {
            if trace.len() == 16 {
                trace.remove(0);
            }
            trace.push(state);
        }
        Ok((focused(ctx, identities)?.as_deref() == Some("B")).then_some(()))
    });
    save(
        &ctx.opt.output.join("forward-release-trace.json"),
        &json!(trace),
    )?;
    forward?;
    results.insert("forward".into(), status(ctx, shell)?);
    Ok(())
}
fn reverse(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    for title in ["C", "B", "A1"] {
        focus(ctx, shell, title)?;
    }
    let (proc, commits, offset) = held(ctx, shell, true, 1)?;
    let previewed = preview(ctx, shell, identities, commits, offset)?;
    native_selection(&previewed, identities, "C")?;
    ensure(
        previewed["picker"]["key"] == "lumen-fixture-c",
        "Reverse preview wrong app",
    )?;
    proc.release()?;
    wait("reverse release C", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("C")).then_some(()))
    })?;
    results.insert("reverse".into(), status(ctx, shell)?);
    Ok(())
}
fn cancel(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    for title in ["C", "B", "A1"] {
        focus(ctx, shell, title)?;
    }
    let (mut proc, commits, offset) = held(ctx, shell, false, 1)?;
    native_selection(
        &preview(ctx, shell, identities, commits, offset)?,
        identities,
        "B",
    )?;
    proc.key(1)?;
    proc.release()?;
    wait("cancelled picker", || {
        Ok((status(ctx, shell)?["picker"]["phase"] == "cancelled").then_some(()))
    })?;
    ensure(
        focused(ctx, identities)?.as_deref() == Some("A1"),
        "Escape changed native focus",
    )?;
    results.insert("cancel".into(), status(ctx, shell)?);
    Ok(())
}
fn cycle(
    ctx: &mut Context,
    shell: u32,
    identities: &mut Identities,
    results: &mut Results,
) -> Result<()> {
    focus(ctx, shell, "A1")?;
    for target in ["A2", "A3", "A1"] {
        ctx.keys(&["-M", "logo", "-k", "grave", "-m", "logo"])?;
        wait(&format!("same-app next {target}"), || {
            Ok((focused(ctx, identities)?.as_deref() == Some(target)).then_some(()))
        })?;
    }
    ctx.keys(&[
        "-M", "logo", "-M", "shift", "-k", "grave", "-m", "shift", "-m", "logo",
    ])?;
    wait("same-app previous", || {
        Ok((focused(ctx, identities)?.as_deref() == Some("A3")).then_some(()))
    })?;
    results.insert("cycle".into(), status(ctx, shell)?);
    Ok(())
}
