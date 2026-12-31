use super::*;

pub(super) fn prepare(ctx: &mut Context) -> Result<()> {
    if ctx.opt.effects {
        ensure(
            fs::read_to_string(ctx.opt.output.join("sway.log"))?.contains("llvmpipe"),
            "Software effects renderer not witnessed",
        )?;
    }
    ensure(
        ctx.native("get_version")?["space_transfer_guard"] == 3,
        "Native captured transfer capability absent",
    )?;
    command(ctx, &[0], false, "capability-dispatch")?;
    let event_tool = ctx.swaymsg.clone();
    ctx.launch(
        &event_tool,
        &[
            "-m",
            "-r",
            "-t",
            "subscribe",
            "[\"window\",\"workspace\",\"output\"]",
        ],
        "transfer-events.jsonl",
        false,
    )?;
    ctx.sway(&format!("[con_id={}] move container to workspace 2; [con_id={}] move workspace to output HEADLESS-1",
            ctx.captured[3]["id"],ctx.captured[3]["id"]),true)?;
    ctx.sway("focus output HEADLESS-1; workspace 1", true)?;
    let registered = ctx.named("lumen-spaces", &["status"])?;
    fs::write(ctx.opt.output.join("initial-policy.json"), registered)?;
    Ok(())
}

pub(super) fn open(ctx: &mut Context, id: &Value) -> Result<Value> {
    ctx.ipc("open", &[&id.to_string()])?;
    let ui = ready(ctx)?;
    ensure(
        ctx.ipc("display", &["HEADLESS-1"])? == "true",
        "Actual desktop display selector unavailable",
    )?;
    let destination = ui["desktops"]
        .as_array()
        .ok_or("Desktop catalog absent")?
        .iter()
        .find(|d| d["name"] == "2")
        .cloned()
        .ok_or("Native destination catalog absent")?;
    ctx.pointer_start()?;
    Ok(destination)
}

pub(super) fn cancel(ctx: &mut Context, id: &Value) -> Result<Value> {
    let initial = frame(ctx, id)?;
    begin(ctx)?;
    ensure(
        frame(ctx, id)? == initial && ctx.ui()?["drag"]["commits"] == 0,
        "Preview moved native window",
    )?;
    ctx.key(&["-k", "Escape"])?;
    ctx.release()?;
    wait("actual offer cancelled", || {
        Ok((ctx.ui()?["drag"]["active"] == false).then_some(()))
    })?;
    ensure(
        frame(ctx, id)? == initial && ctx.ui()?["drag"]["commits"] == 0,
        "Escape moved native source",
    )?;
    Ok(initial)
}

pub(super) fn cancel_cards(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    id: &Value,
) -> Result<()> {
    ready(ctx)?;
    crate::desktop_card::escape_cancel(ctx, id)?;
    crate::desktop_card::disabled_press_cancel(ctx, id)?;
    checks.push("Actual card Escape and a physically pressed card disabled by observed owner refresh retire without \
        transfer or deferred click replay");
    crate::desktop_card::outside_cancel(ctx, id)?;
    checks.push("Physical ordinary card drag released outside Overview cancels without moving, activating or \
        committing the source");
    Ok(())
}

pub(super) fn drop(ctx: &mut Context, id: &Value, destination: &Value) -> Result<Value> {
    let focused_before = owner(ctx)?;
    crate::desktop_card::begin(ctx, id)?;
    save(
        &ctx.opt.output.join("before-physical-drop-tree.json"),
        &ctx.native("get_tree")?,
    )?;
    save(
        &ctx.opt.output.join("before-physical-drop-ui.json"),
        &ctx.ui()?,
    )?;
    drop_on(ctx, destination)?;
    Ok(focused_before)
}

pub(super) fn committed(ctx: &mut Context, id: &Value) -> Result<()> {
    wait("actual captured Qt drop committed", || {
        let observed = ctx.ui()?;
        if observed["drag"]["error"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        {
            save(
                &ctx.opt.output.join("failed-physical-drop-tree.json"),
                &ctx.native("get_tree")?,
            )?;
            return Err(fail(format!(
                "Captured native transfer refused: {}",
                observed["drag"]["error"]
            )));
        }
        Ok((observed["drag"]["commits"] == 1 && location(ctx, id)?["name"] == "2").then_some(()))
    })?;
    Ok(())
}

pub(super) fn verify_target(
    ctx: &mut Context,
    id: &Value,
    initial: &Value,
    focused_before: &Value,
) -> Result<()> {
    ensure(
        owner(ctx)?["id"] == focused_before["id"] && owner(ctx)?["focused"] == true,
        "Drop activated target desktop instead of retaining Overview focus",
    )?;
    let moved = frame(ctx, id)?;
    ensure(
        moved["rect"] == initial["rect"]
            && moved["foreign"] == initial["foreign"]
            && moved["pid"] == initial["pid"],
        "Same-output drop changed frame or live source identity",
    )?;
    ctx.picture("desktop-transfer-existing.png")?;
    Ok(())
}
