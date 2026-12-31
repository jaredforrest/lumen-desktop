use super::*;

fn logical(ctx: &Context, name: &str) -> Result<Value> {
    ctx.status()?["workspaces"]
        .as_array()
        .ok_or("Missing workspaces")?
        .iter()
        .find(|item| item["name"] == name)
        .cloned()
        .ok_or_else(|| fail(format!("Missing logical desktop {name}")))
}
fn native(ctx: &Context, name: &str) -> Result<Value> {
    ctx.native(name)?
        .ok_or_else(|| fail(format!("Missing native window {name}")))
}
fn focused_workspace(ctx: &Context) -> Result<Value> {
    ctx.sway(&["-t", "get_workspaces"])?
        .as_array()
        .ok_or("Missing native workspaces")?
        .iter()
        .find(|item| item["focused"] == true)
        .cloned()
        .ok_or("Missing focused workspace".into())
}
fn point(ctx: &Context, name: &str, ratio: f64) -> Result<(f64, f64)> {
    let value: Value = serde_json::from_str(&ctx.ipc("geometry", &[name])?)?;
    need(value.is_object(), format!("Control {name} has no geometry"))?;
    let overview = find_node(&ctx.tree()?, |node| node["name"] == "Window Overview")
        .ok_or("Native Overview window absent")?;
    let rect = &overview["rect"];
    Ok((
        rect["x"].as_f64().ok_or("Overview x")?
            + value["x"].as_f64().ok_or("Control x")?
            + value["width"].as_f64().ok_or("Control width")? * ratio,
        rect["y"].as_f64().ok_or("Overview y")?
            + value["y"].as_f64().ok_or("Control y")?
            + value["height"].as_f64().ok_or("Control height")? * 0.5,
    ))
}
fn order(ctx: &Context, output: &Value) -> Result<Vec<Value>> {
    Ok(ctx.status()?["workspaces"]
        .as_array()
        .ok_or("Missing workspaces")?
        .iter()
        .filter(|item| item["outputId"] == *output)
        .map(|item| item["logicalId"].clone())
        .collect())
}
fn ui_ready(ctx: &Context) -> Result<bool> {
    let state = ctx.ui()?;
    Ok(state["visible"] == true
        && state["busy"] == false
        && state["workspaces"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()))
}
fn workspace_names(ctx: &Context) -> Result<BTreeSet<String>> {
    Ok(ctx
        .sway(&["-t", "get_workspaces"])?
        .as_array()
        .ok_or("Missing native workspaces")?
        .iter()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let (first, mini, hidden, pids) = windows::launch(ctx)?;
    let (source, output, created) = windows::create(ctx)?;
    let before: BTreeMap<&str, Value> = [
        ("desktop-visible", first["id"].clone()),
        ("desktop-minimized", mini["id"].clone()),
        ("desktop-hidden", hidden["id"].clone()),
    ]
    .into_iter()
    .collect();

    windows::remove(ctx, &source, &created, &before)?;
    windows::verify(ctx, &created, pids)?;
    windows::restore(ctx, &mini, &hidden, &created, &before)?;
    let mut checks = vec![
        "Empty logical desktop survives separate backend processes without native focus change",
        "Populated removal migrates visible, minimized and hidden saved placements without closing or changing \
            PID/container identity",
        "Restoring minimized and hidden windows uses surviving desktop",
    ];

    let dormant = outputs::minimize(ctx, &before, &created, &output)?;
    outputs::dormant(ctx, &first, &mini, &hidden, &dormant)?;
    checks.push("Removing a fully minimized desktop preserves hidden state; restore recreates dormant destination on \
        its saved output even when another display was focused");

    outputs::reverse(ctx, &output)?;
    outputs::disconnect(ctx)?;
    checks.push("Manual order is identity-preserving and disables recent order; dormant desktop remains reachable \
        after output disconnect");
    save(
        &ctx.opt.output.join("backend-checks.json"),
        &json!({"passed":true,"checks":checks}),
    )?;

    open_overview(ctx, &first, &output, &mut checks)?;
    let count = overview::create(ctx)?;
    overview::cancel(ctx, count)?;
    checks.push("Overview creates a durable desktop; Escape from removal confirmation preserves every desktop");
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"final":ctx.status()?}),
    )?;
    Ok(())
}

mod groups;
mod order;
mod outputs;
mod overview;
mod windows;
fn reordering(ctx: &mut Context, output: &Value, checks: &mut Vec<&'static str>) -> Result<()> {
    let (ids, first, last) = overview::names(ctx, output)?;
    order::escape(ctx, output, &ids, &first, &last)?;
    checks.push("Escape during genuine held desktop drag cancels order and leaves Overview open");

    order::outside(ctx, output, &ids, &first, &last)?;
    checks.push(
        "Releasing a genuine reorder outside the desktop strip cancels without policy writes",
    );

    let reordered = order::commit(ctx, output, &ids, &first, &last)?;
    checks.push("Native pointer release commits exact same-output order; no preview writes policy");

    overview::expand(ctx)?;
    order::preview(ctx, output, &reordered)?;
    order::keyboard(ctx, output, &reordered)?;
    checks.push("Keyboard order preview cancels on Escape and commits on Return");

    Ok(())
}
fn group_controls(ctx: &mut Context, checks: &mut Vec<&'static str>) -> Result<()> {
    groups::open(ctx)?;
    groups::enable(ctx)?;
    let (member, revision) = groups::select(ctx)?;
    groups::outside(ctx, revision)?;
    groups::create(ctx, revision)?;
    groups::verify(ctx, &member)?;
    checks.push("Production New Group commits on release; releasing outside cancels without native membership writes");

    groups::disable(ctx)?;
    checks.push("Production Window Groups dialog enables by native pointer and disables by native keyboard without \
        closing Overview");
    Ok(())
}

fn open_overview(
    ctx: &mut Context,
    first: &Value,
    output: &Value,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    overview::instrument(ctx)?;
    overview::open(ctx, first)?;
    reordering(ctx, output, checks)?;
    group_controls(ctx, checks)?;
    Ok(())
}
