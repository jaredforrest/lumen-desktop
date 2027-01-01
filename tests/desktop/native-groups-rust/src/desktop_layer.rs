//! Actual exclusive-layer keyboard ownership across captured family movement.
use super::*;
use lumen_spaces::transfer;
fn layer_status(ctx: &Context, path: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.named(
        "quickshell",
        &["-p", &text(path), "ipc", "call", "transferLayer", "status"],
    )?)?)
}
fn focused(tree: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    all.into_iter()
        .filter(|node| node["focused"] == true && node["pid"].as_i64().is_some_and(|pid| pid > 0))
        .cloned()
        .collect()
}
fn presses(ctx: &Context, start: usize) -> Result<Vec<String>> {
    let content = fs::read_to_string(ctx.opt.output.join("client.log"))?;
    ensure(
        content.len() >= start,
        "Native client log retired unexpectedly",
    )?;
    Ok(content[start..]
        .lines()
        .filter(|line| line.starts_with("key ") && line.ends_with(" 1"))
        .map(str::to_owned)
        .collect())
}
fn layer_key(ctx: &Context, path: &Path, key: &str, label: &str) -> Result<()> {
    let before = layer_status(ctx, path)?;
    ensure(
        before["active"] == true && before["visible"] == true,
        "Actual layer must own keyboard before key",
    )?;
    let client_start = fs::read_to_string(ctx.opt.output.join("client.log"))?.len();
    ctx.key(&[key])?;
    let after = wait("actual layer key press", || {
        let now = layer_status(ctx, path)?;
        Ok(
            (now["pressed"].as_i64() == before["pressed"].as_i64().map(|n| n + 1)
                && now["lastText"] == key)
                .then_some(now),
        )
    })?;
    let clients = presses(ctx, client_start)?;
    save(
        &ctx.opt.output.join(format!("layer-{label}-key.json")),
        &json!({"before":before,"after":after,"nativeClientPresses":clients}),
    )?;
    ensure(
        clients.is_empty(),
        "Exclusive-layer key reached a native client",
    )
}
fn visible_outputs(ctx: &Context) -> Result<Value> {
    let rows = ctx.native("get_outputs")?;
    Ok(Value::Array(rows.as_array().ok_or("Native output list absent")?.iter()
        .map(|row|json!({"id":row["id"],"name":row["name"],"current_workspace":row["current_workspace"]})).collect()))
}
fn identity(node: &Value) -> Value {
    json!({"id":node["id"],"pid":node["pid"],"foreign":node["foreign_toplevel_identifier"],
            "parent":node["lumen_relationships"]["parent"],"floating":node["floating"],"state":node["lumen_state"]})
}
pub(super) fn run(ctx: &mut Context) -> Result<()> {
    let (source, remaining, child, before_outputs) = input::prepare(ctx)?;
    let layer_path = input::capture_layer(ctx)?;
    let members = input::transfer_family(ctx, &source, &child, &layer_path)?;
    input::wait_transfer(ctx, &source, &child)?;
    let after = input::verify_family(ctx, &source, &members)?;
    input::verify_layer(ctx, &before_outputs, &layer_path, &after)?;
    let restored = restore::dismiss(ctx, &layer_path)?;
    let (outputs, focused_views, key_receipts) = restore::send_key(
        ctx,
        LayerViews {
            source: &source,
            remaining: &remaining,
            child: &child,
        },
        &before_outputs,
        &layer_path,
        &restored,
    )?;
    restore::verify_focus(
        &remaining,
        &before_outputs,
        &key_receipts,
        &outputs,
        &focused_views,
    )?;
    ctx.result(&["Real exclusive layer owns physical keys before and after captured family movement", "Transferred \
        family retains exact native identity, roles, frames and child offsets without target \
        activation", "Layer closure restores remaining origin view and physical input without reactivating moved \
        family"])
}
mod input;
mod restore;

struct LayerViews<'a> {
    source: &'a Value,
    remaining: &'a Value,
    child: &'a Value,
}
