use super::*;

pub(super) fn launch(ctx: &mut Context) -> Result<usize> {
    ensure(
        truth(&ctx.native("get_version")?["native_window_groups"]),
        "Native group capability missing",
    )?;
    ensure(
        !truth(&state(ctx)?["enabled"]),
        "Groups enabled before fixture input",
    )?;
    ctx.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log", false)?;
    let client = ctx.opt.client.clone();
    let client_index = ctx.launch(&client, &[], "client.log", true)?;
    wait("four relationship windows", || {
        let tree = ctx.native("get_tree")?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok((all
            .iter()
            .filter(|row| {
                row["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("Relationship "))
            })
            .count()
            == 4)
            .then_some(()))
    })?;
    Ok(client_index)
}

pub(super) fn enable(ctx: &mut Context) -> Result<()> {
    ctx.sway("[app_id=\"org.example.*\"] floating enable", true)?;
    ctx.captured = (0..4)
        .map(|n| {
            ctx.window(n)?
                .ok_or_else(|| fail(format!("Missing Relationship {n}")))
        })
        .collect::<Result<Vec<_>>>()?;
    act(ctx, "on", "", true, None)?;
    wait("three native groups", || {
        Ok((state(ctx)?["groups"]
            .as_array()
            .is_some_and(|g| g.len() == 3))
        .then_some(()))
    })?;
    ensure(
        group(ctx, 0)?["id"] == group(ctx, 2)?["id"]
            && group(ctx, 0)?["id"] != group(ctx, 1)?["id"],
        "Native parent/group ownership incorrect",
    )?;
    Ok(())
}

pub(super) fn stale(ctx: &mut Context) -> Result<Value> {
    let stale = state(ctx)?["revision"].clone();
    let g = group(ctx, 0)?["id"].clone();
    act(ctx, "select", &g.to_string(), true, None)?;
    act(
        ctx,
        "add",
        &format!("{g} {} {}", ctx.captured[1]["id"], ctx.captured[1]["pid"]),
        true,
        None,
    )?;
    ensure(
        group(ctx, 0)?["id"] == group(ctx, 1)?["id"]
            && group(ctx, 0)?["members"]
                .as_array()
                .is_some_and(|m| m.len() == 3),
        "Native add failed",
    )?;
    act(ctx, "off", "", false, Some(stale))?;
    ensure(truth(&state(ctx)?["enabled"]), "Stale off changed state")?;
    Ok(g)
}

pub(super) fn reject_wrong_pid(ctx: &mut Context, g: &Value) -> Result<()> {
    let pid = integer(&ctx.captured[3]["pid"])?;
    for wrong in [pid + 1, pid + 4_294_967_296] {
        act(
            ctx,
            "add",
            &format!("{g} {} {wrong}", ctx.captured[3]["id"]),
            false,
            None,
        )?;
    }
    act(
        ctx,
        "remove",
        &format!("{g} {} {}", ctx.captured[1]["id"], ctx.captured[1]["pid"]),
        true,
        None,
    )?;
    ensure(
        group(ctx, 1)?["id"] != group(ctx, 0)?["id"]
            && truth(&group(ctx, 1)?["selected"])
            && group_hidden(&group(ctx, 0)?)?,
        "Native remove/selection incorrect",
    )?;
    Ok(())
}

pub(super) fn focus(ctx: &mut Context) -> Result<()> {
    ctx.sway(&format!("[con_id={}] focus", ctx.captured[0]["id"]), true)?;
    wait("native group focus", || {
        Ok(truth(&group(ctx, 0)?["selected"]).then_some(()))
    })?;
    ensure(
        group(ctx, 0)?["members"]
            .as_array()
            .ok_or("Members")?
            .iter()
            .all(|m| !truth(&m["group_hidden"])),
        "Focused group hidden",
    )?;
    keyboard_recipient(ctx, 0)?;
    Ok(())
}

pub(super) fn press(ctx: &mut Context) -> Result<Vec<Value>> {
    for (n, x) in [(0, 400), (1, 40), (2, 400), (3, 400)] {
        ctx.sway(
            &format!("[con_id={}] move position {x} 40", ctx.captured[n]["id"]),
            true,
        )?;
    }
    let before = (0..4)
        .map(|n| placement(ctx, n))
        .collect::<Result<Vec<_>>>()?;
    ctx.pointer_start()?;
    ctx.move_pointer(100., 100.)?;
    ctx.press()?;
    ctx.release()?;
    pause(80);
    ensure(
        !truth(&group(ctx, 1)?["selected"]),
        "Hidden group received pointer click",
    )?;
    Ok(before)
}

pub(super) fn second(ctx: &mut Context) -> Result<()> {
    ctx.sway(&format!("[con_id={}] focus", ctx.captured[0]["id"]), true)?;
    keyboard_recipient(ctx, 0)?;
    ctx.sway(&format!("[con_id={}] focus", ctx.captured[1]["id"]), true)?;
    wait("second group focus", || {
        Ok(truth(&group(ctx, 1)?["selected"]).then_some(()))
    })?;
    keyboard_recipient(ctx, 1)?;
    Ok(())
}

pub(super) fn modal(ctx: &mut Context, client_index: usize) -> Result<()> {
    ctx.write(client_index, "modal\n")?;
    wait("actual modal child", || {
        Ok(
            truth(&ctx.window(2)?.ok_or("Modal missing")?["lumen_relationships"]["modal"])
                .then_some(()),
        )
    })?;
    ctx.sway(&format!("[con_id={}] focus", ctx.captured[0]["id"]), true)?;
    keyboard_recipient(ctx, 2)?;
    ensure(
        truth(&group(ctx, 0)?["selected"]) && group(ctx, 2)?["id"] == group(ctx, 0)?["id"],
        "Modal group routing incorrect",
    )?;
    ctx.write(client_index, "unmodal\n")?;
    wait("unmodal child", || {
        Ok(
            (!truth(&ctx.window(2)?.ok_or("Child missing")?["lumen_relationships"]["modal"]))
                .then_some(()),
        )
    })?;
    Ok(())
}
