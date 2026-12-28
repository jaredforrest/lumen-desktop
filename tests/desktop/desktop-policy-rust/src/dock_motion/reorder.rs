use super::*;
pub(super) fn persist(
    ctx: &mut Context,
    shell: usize,
    qml: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    drag(ctx, "a", "c")?;
    ctx.release()?;
    let expected = vec!["fixture-b", "fixture-a", "fixture-c", "unknown-retained"];
    verify(ctx, &expected)?;
    checks.push("Actual read-only settings polls preserve held pointer capture and exact intent across all drag cases");
    checks.push("Physical app reorder emits one captured write and preserves unknown pins");
    restart(ctx, shell, qml, &expected)?;
    checks.push("Production Dock and SettingsState reconstruct captured order after restart");
    invalid(ctx, &expected)?;
    checks.push("Document section drop does not reorder, remove, activate, or retarget");
    reverse(ctx)?;
    checks.push("Reverse physical reorder captures the reconstructed source and destination");
    Ok(())
}
fn verify(ctx: &Context, expected: &[&str]) -> Result<()> {
    wait("Dock pin reorder", || {
        Ok((pins(&state(ctx)?)? == expected && state(ctx)?["busy"] == false).then_some(()))
    })?;
    need(
        writes(ctx)?.len() == 3
            && writes(ctx)?[2] == json!({"key":"dockPins","value":expected})
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "First Dock write invalid",
    )?;
    Ok(())
}
fn restart(ctx: &mut Context, mut shell: usize, qml: &str, expected: &[&str]) -> Result<()> {
    ctx.children[shell].stop(libc::SIGTERM)?;
    ctx.move_pointer((30.0, 400.0))?;
    shell = ctx.launch("quickshell", &["-p", &qml], "shell-restart.log", false)?;
    let _ = shell;
    wait("Dock restart", || {
        Ok((state(ctx)?["ready"] == true && state(ctx)?["busy"] == false).then_some(()))
    })?;
    need(pins(&state(ctx)?)? == expected, "Dock restart lost order")?;
    Ok(())
}
fn invalid(ctx: &mut Context, expected: &[&str]) -> Result<()> {
    drag(ctx, "c", "folder:/synthetic/folder")?;
    ctx.release()?;
    wait("Dock invalid drop", || {
        Ok((state(ctx)?["dragging"] == false).then_some(()))
    })?;
    need(
        writes(ctx)?.len() == 3
            && pins(&state(ctx)?)? == expected
            && state(ctx)?["activations"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "Document drop mutated Dock",
    )?;
    Ok(())
}
fn reverse(ctx: &mut Context) -> Result<()> {
    drag(ctx, "c", "b")?;
    ctx.release()?;
    let expected = vec!["fixture-c", "fixture-b", "fixture-a", "unknown-retained"];
    wait("Dock reverse reorder", || {
        Ok((pins(&state(ctx)?)? == expected && state(ctx)?["busy"] == false).then_some(()))
    })?;
    need(
        writes(ctx)?.len() == 4 && writes(ctx)?[3]["value"] == json!(expected),
        "Reverse Dock write invalid",
    )?;
    Ok(())
}
