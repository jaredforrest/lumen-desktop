use super::*;

pub(super) fn hidden_window(ctx: &mut Context, id: &Value) -> Result<()> {
    let a = ctx.captured[0]["id"].clone();
    ctx.sway(&format!("[con_id={a}] lumen_window minimize"), true)?;
    wait("unrelated native window hidden in scratchpad", || {
        Ok((location(ctx, &a)?["name"] == "__i3_scratch"
            && native_window(ctx, 0)?["lumen_state"]["minimised"] == true)
            .then_some(()))
    })?;
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    let hidden_before = frame(ctx, &a)?;
    let (_, _, _, empty_with_hidden) = capture(ctx, id, "lumen:fixture-empty-with-hidden-window")?;
    command(
        ctx,
        &empty_with_hidden,
        true,
        "absent-slot-unrelated-hidden-window",
    )?;
    ensure(
        frame(ctx, &a)? == hidden_before,
        "Empty-target transfer changed unrelated hidden window",
    )?;
    let (_, _, _, back) = capture(ctx, id, "2")?;
    command(ctx, &back, true, "hidden-window-source-return")?;
    ctx.sway(&format!("[con_id={a}] scratchpad show"), true)?;
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    Ok(())
}

pub(super) fn locked(ctx: &mut Context, id: &Value) -> Result<()> {
    let (_, _, _, wire) = capture(ctx, id, "1")?;
    let locker = ctx.opt.locker.clone();
    let li = ctx.launch(&locker, &[], "transfer-lock.log", true)?;
    wait("actual lock", || {
        Ok(truth(&ctx.groups()?["locked"]).then_some(()))
    })?;
    command(ctx, &wire, false, "locked")?;
    ctx.write(li, "u\n")?;
    wait("lock reaped", || {
        Ok(ctx.procs[li].0.try_wait()?.map(|_| ()))
    })?;
    wait("actual unlock", || {
        Ok((ctx.groups()?["locked"] == false).then_some(()))
    })?;
    Ok(())
}

pub(super) fn tiled(ctx: &mut Context, id: &Value) -> Result<()> {
    // Exercise actual native ordinary movement before the new absent-slot UI case.
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    let (_, _, _, wire) = capture(ctx, id, "1")?;
    command(ctx, &wire, true, "ordinary-positive")?;
    ensure(
        location(ctx, id)?["name"] == "1" && owner(ctx)?["focused"] == true,
        "Typed ordinary move changed focus or missed destination",
    )?;
    Ok(())
}

pub(super) fn create(ctx: &mut Context) -> Result<Value> {
    ready(ctx)?;
    let prior = ctx.ui()?["desktops"]
        .as_array()
        .ok_or("Catalog")?
        .iter()
        .map(|d| d["logicalId"].clone())
        .collect::<Vec<_>>();
    ctx.ipc("create", &[])?;
    let empty = wait("actual logical empty desktop created", || {
        let u = ctx.ui()?;
        Ok(u["desktops"]
            .as_array()
            .and_then(|d| {
                d.iter().find(|d| {
                    d["persistent"] == true && d["id"].is_null() && !prior.contains(&d["logicalId"])
                })
            })
            .cloned())
    })?;
    Ok(empty)
}

pub(super) fn drop(ctx: &mut Context, id: &Value, empty: &Value) -> Result<()> {
    ready(ctx)?;
    begin(ctx)?;
    drop_on(ctx, empty)?;
    wait("physical empty-slot drop committed", || {
        if ctx.ui()?["drag"]["error"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        {
            save(
                &ctx.opt.output.join("failed-empty-drop-tree.json"),
                &ctx.native("get_tree")?,
            )?;
        }
        Ok(
            (ctx.ui()?["drag"]["commits"] == 2 && location(ctx, id)?["name"] == empty["name"])
                .then_some(()),
        )
    })?;
    ensure(
        owner(ctx)?["focused"] == true,
        "Empty destination creation activated its desktop",
    )?;
    Ok(())
}

pub(super) fn explicit(ctx: &mut Context, id: &Value, initial: &Value) -> Result<()> {
    let back = ctx.ui()?["desktops"]
        .as_array()
        .ok_or("Catalog")?
        .iter()
        .find(|d| d["name"] == "1")
        .cloned()
        .ok_or("Original desktop retired")?;
    ctx.ipc(
        "legacyMove",
        &[back["logicalId"]
            .as_str()
            .ok_or("Original logical identity")?],
    )?;
    wait("existing explicit move compatibility", || {
        Ok((location(ctx, id)?["name"] == "1" && ctx.ui()?["busy"] == false).then_some(()))
    })?;
    ensure(
        frame(ctx, id)?["foreign"] == initial["foreign"],
        "Explicit move replaced live source",
    )?;
    Ok(())
}
