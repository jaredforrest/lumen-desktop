use super::*;

pub(super) fn workspace(ctx: &mut Context) -> Result<()> {
    ctx.sway(
        &format!(
            "[con_id={}] move container to workspace 2",
            ctx.captured[0]["id"]
        ),
        true,
    )?;
    wait("native workspace split", || {
        Ok((group(ctx, 0)?["workspace"] != group(ctx, 1)?["workspace"]).then_some(()))
    })?;
    let g0 = group(ctx, 0)?;
    act(
        ctx,
        "add",
        &format!(
            "{} {} {}",
            g0["id"], ctx.captured[3]["id"], ctx.captured[3]["pid"]
        ),
        false,
        None,
    )?;
    Ok(())
}

pub(super) fn disconnect(ctx: &mut Context) -> Result<()> {
    ctx.sway("move workspace to output HEADLESS-2", true)?;
    let retained = group(ctx, 0)?["id"].clone();
    ctx.sway("output HEADLESS-2 disable", true)?;
    wait("retained group after output removal", || {
        Ok(state(ctx)?["groups"]
            .as_array()
            .filter(|g| g.iter().any(|row| row["id"] == retained))
            .map(|_| ()))
    })?;
    ensure(
        ctx.window(0)?.ok_or("Window 0 missing")?["pid"] == ctx.captured[0]["pid"],
        "Output removal replaced document",
    )?;
    Ok(())
}

pub(super) fn close(ctx: &mut Context, client_index: usize) -> Result<()> {
    ctx.write(client_index, "close-second\n")?;
    wait("destroyed second window", || {
        Ok(ctx.window(1)?.is_none().then_some(()))
    })?;
    ensure(
        state(ctx)?["groups"]
            .as_array()
            .ok_or("Groups")?
            .iter()
            .all(|g| {
                g["members"]
                    .as_array()
                    .is_some_and(|m| m.iter().all(|member| member["id"] != ctx.captured[1]["id"]))
            }),
        "Destroyed member remained",
    )?;
    Ok(())
}

pub(super) fn launch(ctx: &mut Context) -> Result<(usize, Value)> {
    let incoming = ctx.launch(
        Path::new("foot"),
        &["--app-id=org.example.GroupIncoming", "sleep", "60"],
        "incoming.log",
        false,
    )?;
    let new_window = wait("incoming native window", || {
        let tree = ctx.native("get_tree")?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .find(|row| row["app_id"] == "org.example.GroupIncoming")
            .cloned())
    })?;
    Ok((incoming, new_window))
}

pub(super) fn selected(ctx: &mut Context, new_window: &Value) -> Result<()> {
    wait("incoming selected group", || {
        Ok(state(ctx)?["groups"]
            .as_array()
            .and_then(|g| {
                g.iter()
                    .find(|group| super::changes::contains(group, &new_window["id"]))
                    .filter(|group| truth(&group["selected"]))
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn exit(ctx: &mut Context, incoming: usize, new_window: &Value) -> Result<()> {
    ensure(
        crate::child_group::signal(&mut ctx.procs[incoming].0, libc::SIGTERM),
        "Could not stop owned process group",
    )?;
    wait("incoming process exit", || {
        Ok(ctx.procs[incoming].0.try_wait()?.map(|_| ()))
    })?;
    wait("incoming group retirement", || {
        Ok(state(ctx)?["groups"]
            .as_array()
            .filter(|g| {
                g.iter().all(|group| {
                    group["members"].is_array()
                        && !super::changes::contains(group, &new_window["id"])
                })
            })
            .map(|_| ()))
    })?;
    Ok(())
}

pub(super) fn shutdown(ctx: &mut Context) -> Result<()> {
    act(ctx, "off", "", true, None)?;
    ensure(
        crate::child_group::signal(&mut ctx.procs[1].0, libc::SIGTERM),
        "Could not stop owned process group",
    )?;
    let status = wait("clean compositor shutdown", || {
        Ok(ctx.procs[1].0.try_wait()?)
    })?;
    ensure(status.success(), format!("Compositor exited {status}"))?;
    Ok(())
}
