use super::*;

pub(crate) fn native_window(ctx: &Context, n: usize) -> Result<Value> {
    ctx.window(n)?
        .ok_or_else(|| fail(format!("Window {n} absent")))
}
pub(crate) fn owner(ctx: &Context) -> Result<Value> {
    let tree = ctx.native("get_tree")?;
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    all.into_iter()
        .find(|n| n["pid"] == ctx.shell_pid && n["name"] == "Window Overview")
        .cloned()
        .ok_or_else(|| fail("Native owned Overview absent"))
}
pub(crate) fn location(ctx: &Context, id: &Value) -> Result<Value> {
    fn walk(node: &Value, id: &Value, workspace: &Value, output: &Value) -> Option<Value> {
        let workspace = if node["type"] == "workspace" {
            node
        } else {
            workspace
        };
        let output = if node["type"] == "output" {
            node
        } else {
            output
        };
        if node["id"] == *id {
            return Some(
                json!({"workspace":workspace["id"],"name":workspace["name"],"output":output["id"],
                        "outputName":output["name"]}),
            );
        }
        for key in ["nodes", "floating_nodes"] {
            for child in node[key].as_array().into_iter().flatten() {
                if let Some(found) = walk(child, id, workspace, output) {
                    return Some(found);
                }
            }
        }
        None
    }
    walk(&ctx.native("get_tree")?, id, &Value::Null, &Value::Null)
        .ok_or_else(|| fail("Native source location absent"))
}
pub(crate) fn frame(ctx: &Context, id: &Value) -> Result<Value> {
    let tree = ctx.native("get_tree")?;
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    let n = all
        .into_iter()
        .find(|n| n["id"] == *id)
        .ok_or("Captured native node absent")?;
    Ok(
        json!({"id":n["id"],"pid":n["pid"],"foreign":n["foreign_toplevel_identifier"],"rect":n["rect"],
                "window_rect":n["window_rect"],"state":n["lumen_state"],"floating":n["floating"],
                "fullscreen":n["fullscreen_mode"],"location":location(ctx,id)?}),
    )
}
pub(crate) fn stable(ctx: &Context) -> Result<Value> {
    let mut previous = Value::Null;
    wait("settled private native state", || {
        let now = ctx.native("get_tree")?;
        if previous == now {
            return Ok(Some(now));
        }
        previous = now;
        Ok(None)
    })
}
pub(crate) fn command(ctx: &Context, wire: &[u8], accepted: bool, label: &str) -> Result<()> {
    let before = stable(ctx)?;
    let hex = wire.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let output = Command::new(&ctx.swaymsg)
        .args(["-r", &format!("lumen_space_transfer {hex}")])
        .env_clear()
        .envs(&ctx.vars)
        .output()?;
    let reply: Value = serde_json::from_slice(&output.stdout)?;
    let after = stable(ctx)?;
    save(
        &ctx.opt.output.join(format!("transfer-{label}.json")),
        &json!({"before":before,"reply":reply,"after":after,"exit":output.status.code(),
                "stderr":String::from_utf8_lossy(&output.stderr),"wireHex":hex}),
    )?;
    ensure(
        reply
            .as_array()
            .is_some_and(|r| r.len() == 1 && r[0]["success"] == accepted),
        format!("Transfer result {label}: {reply}"),
    )?;
    if accepted {
        ensure(output.status.success(), "Native positive transport failed")?;
    } else {
        ensure(
            !output.status.success()
                && reply[0]["error"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("LST_REJECTED:")),
            "Rejection did not prove preflight refusal",
        )?;
        ensure(
            before == after,
            format!("Rejected native transfer mutated state: {label}"),
        )?;
    }
    Ok(())
}
pub(crate) fn capture(
    ctx: &Context,
    id: &Value,
    name: &str,
) -> Result<(Value, Value, Value, Vec<u8>)> {
    let tree = stable(ctx)?;
    let snapshot = transfer::snapshot(&tree)?;
    let source = transfer::source(&tree, id)?;
    let rows = ctx.native("get_workspaces")?;
    let live = rows
        .as_array()
        .ok_or("Native workspaces absent")?
        .iter()
        .find(|w| w["name"] == name);
    let desktop = json!({"logicalId":"fixture-logical-slot","name":name,"id":live.map(|w|w["id"].clone()),
            "output":live.map(|w|w["output"].clone()).unwrap_or(json!("HEADLESS-1"))});
    let destination = transfer::destination(&tree, &desktop)?;
    let wire = transfer::packet(&snapshot, &source, &destination)?;
    Ok((snapshot, source, destination, wire))
}
pub(crate) fn ready(ctx: &Context) -> Result<Value> {
    ctx.ipc("refresh", &[])?;
    wait("production captured Overview ready", || {
        let u = ctx.ui()?;
        Ok((u["visible"] == true
            && u["busy"] == false
            && u["snapshot"].is_object()
            && u["windows"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|w| w["id"] == ctx.captured[1]["id"] && w["transfer"].is_object())
            }))
        .then_some(u))
    })
}
