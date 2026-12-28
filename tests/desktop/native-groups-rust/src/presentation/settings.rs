use super::*;

pub(super) fn stale(ctx: &mut Context) -> Result<()> {
    let before = ctx.groups()?;
    ctx.sway(
        &format!(
            "lumen_window groups {} mode all_together",
            integer(&before["revision"])? - 1
        ),
        false,
    )?;
    ensure(
        ctx.groups()? == before,
        "Stale mode revision mutated groups",
    )?;
    ctx.sway(
        &format!("lumen_window groups {} mode invalid", before["revision"]),
        false,
    )?;
    ensure(ctx.groups()? == before, "Invalid mode mutated groups")?;
    Ok(())
}

pub(super) fn lock(ctx: &mut Context) -> Result<usize> {
    let locker = ctx.opt.locker.clone();
    let li = ctx.launch(&locker, &[], "presentation-lock.log", true)?;
    wait("actual lock", || {
        Ok(truth(&ctx.groups()?["locked"]).then_some(()))
    })?;
    let locked = ctx.groups()?;
    ctx.sway(
        &format!(
            "lumen_window groups {} mode all_together",
            locked["revision"]
        ),
        false,
    )?;
    ensure(ctx.groups()? == locked, "Locked command mutated groups")?;
    Ok(li)
}

pub(super) fn reject_locked(ctx: &mut Context, li: usize) -> Result<()> {
    ctx.ipc("desired", &["all_together"])?;
    wait("locked observer receipt", || {
        Ok((ctx.ui()?["state"]["locked"] == true).then_some(()))
    })?;
    ensure(
        ctx.groups()?["window_mode"] == "one_at_a_time",
        "Live setting bypassed lock",
    )?;
    ctx.write(li, "u\n")?;
    wait("lock client reaped", || {
        Ok(ctx.procs[li].0.try_wait()?.map(|_| ()))
    })?;
    mode(ctx, "all_together")?;
    expected(ctx, &[false, false, false, false])?;
    Ok(())
}

pub(super) fn open(ctx: &mut Context) -> Result<()> {
    ctx.ipc("open", &[])?;
    wait("actual Settings mode control", || {
        Ok((ctx.ui()?["settings"]["mode"]["enabled"] == true
            && ctx.ui()?["settings"]["mode"]["focus"] == true)
            .then_some(()))
    })?;
    Ok(())
}

pub(super) fn persist(ctx: &mut Context) -> Result<()> {
    ctx.key(&["-k", "space", "-k", "Down", "-k", "Return"])?;
    wait("physical Settings selection", || {
        let ui = ctx.ui()?;
        Ok(
            (ui["edits"] == json!([{"key":"groupWindowMode","value":"one_at_a_time"}])
                && ctx.groups()?["window_mode"] == "one_at_a_time")
                .then_some(()),
        )
    })?;
    ctx.ipc("close", &[])?;
    ctx.ipc("open", &[])?;
    wait("retained Settings selection", || {
        Ok((ctx.ui()?["settings"]["mode"]["index"] == 1).then_some(()))
    })?;
    ctx.ipc("close", &[])?;
    Ok(())
}
