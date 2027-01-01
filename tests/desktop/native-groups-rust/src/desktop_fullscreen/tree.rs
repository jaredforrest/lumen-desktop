use super::*;

pub(super) fn native_node(ctx: &Context, id: &Value) -> Result<Value> {
    let tree = ctx.native("get_tree")?;
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    all.into_iter()
        .find(|node| node["id"] == *id)
        .cloned()
        .ok_or_else(|| fail("Native captured node retired"))
}
pub(super) fn native_parent(ctx: &Context, id: &Value) -> Result<Value> {
    fn find(node: &Value, id: &Value) -> Option<Value> {
        for key in ["nodes", "floating_nodes"] {
            for child in node[key].as_array().into_iter().flatten() {
                if child["id"] == *id {
                    return Some(node.clone());
                }
                if let Some(parent) = find(child, id) {
                    return Some(parent);
                }
            }
        }
        None
    }
    find(&ctx.native("get_tree")?, id).ok_or_else(|| fail("Native parent unavailable"))
}
pub(super) fn restore_floating(ctx: &Context, frame: &Value) -> Result<()> {
    let id = &frame["id"];
    ctx.sway(
        &format!(
            "[con_id={id}] floating enable; \
            [con_id={id}] resize set width {} px height {} px; \
            [con_id={id}] move position {} px {} px; \
            [con_id={id}] move container to workspace {}",
            frame["rect"]["width"],
            frame["rect"]["height"],
            frame["rect"]["x"],
            frame["rect"]["y"],
            frame["location"]["name"]
        ),
        true,
    )
}

pub(super) fn restore(ctx: &mut Context, id: &Value) -> Result<()> {
    ctx.sway(&format!("[con_id={}] focus", owner(ctx)?["id"]), true)?;
    let (_, _, _, positive) = capture(ctx, id, "1")?;
    command(ctx, &positive, true, "ordinary-after-fullscreen-refusals")?;
    ensure(
        owner(ctx)?["focused"] == true && location(ctx, id)?["name"] == "1",
        "Ordinary transfer after fullscreen refusals failed or stole focus",
    )?;
    ctx.sway(
        &format!("[con_id={id}] move container to workspace 2"),
        true,
    )?;
    Ok(())
}
