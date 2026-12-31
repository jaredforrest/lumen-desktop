use crate::{Context, Result, ensure, fail, integer, nodes, truth, wait};
use serde_json::Value;
use std::fs;
const FIRST: &str = "HEADLESS-1";
fn ui(ctx: &Context) -> Result<Value> {
    ctx.ui()
}
fn ready(ctx: &Context) -> Result<()> {
    ctx.ipc("refresh", &[])?;
    wait("overview revision ready", || {
        let v = ui(ctx)?;
        Ok((!truth(&v["busy"]) && v["revision"] == v["state"]["revision"]).then_some(()))
    })?;
    Ok(())
}
fn point(ctx: &Context, name: &str, output: &str) -> Result<(f64, f64)> {
    let value: Value = serde_json::from_str(&ctx.ipc("geometry", &[name, output])?)?;
    ensure(
        !value.is_null() && value["enabled"] != false,
        format!("Unavailable geometry {name}: {value}"),
    )?;
    let n = |key: &str| {
        value[key]
            .as_f64()
            .ok_or_else(|| fail(format!("Missing {key}: {value}")))
    };
    let mut x = n("x")? + n("width")? * 0.5;
    let mut y = n("y")? + n("height")? * 0.5;
    if output.is_empty() {
        let tree = ctx.native("get_tree")?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        let owner = all
            .into_iter()
            .find(|node| node["name"] == "Window Overview" && node["pid"] == ctx.shell_pid)
            .ok_or("Native Window Overview absent")?;
        x += owner["rect"]["x"].as_f64().ok_or("Overview x")?;
        y += owner["rect"]["y"].as_f64().ok_or("Overview y")?;
    }
    Ok((x, y))
}
fn start(ctx: &mut Context, n: usize) -> Result<(f64, f64)> {
    let prior = ctx.ipc("refreshCount", &[])?;
    wait("membership status cycle", || {
        Ok((ctx.ipc("refreshCount", &[])? != prior).then_some(()))
    })?;
    ready(ctx)?;
    let id = integer(&ctx.captured[n]["id"])?;
    let p = point(ctx, &format!("group-drag-{id}"), "")?;
    ctx.move_pointer(p.0, p.1)?;
    ctx.press()?;
    wait("membership handle press", || {
        Ok((ctx.ipc("handleCaptured", &[&format!("group-drag-{id}")])? == "true").then_some(()))
    })?;
    ctx.move_pointer(p.0 + 14., p.1 + 2.)?;
    wait("native membership drag", || {
        Ok(truth(&ui(ctx)?["drag"]["active"]).then_some(()))
    })?;
    Ok(p)
}
fn group_id(ctx: &Context, n: usize) -> Result<Value> {
    Ok(ctx.group(n)?["id"].clone())
}
fn drag_commits(ctx: &Context, n: i64) -> Result<bool> {
    Ok(ui(ctx)?["drag"]["commits"] == n)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let out = ctx.opt.output.clone();
    overview::open(ctx)?;
    ctx.pointer_start()?;
    let mut checks = Vec::new();
    let original = group_id(ctx, 1)?;
    let target = group_id(ctx, 0)?;
    overview_actions(ctx, &mut checks, &original, &target)?;
    selector_actions(ctx, &mut checks, &target)?;
    let original = group_id(ctx, 1)?;
    interruptions(ctx, &mut checks, &original)?;
    let log = fs::read_to_string(out.join("membership.log"))?;
    ensure(
        !log.contains(" WARN") && !log.contains(" ERROR"),
        "Membership shell emitted warnings",
    )?;
    ctx.result(&checks)?;
    println!("PASS captured group membership native drag");
    Ok(())
}
mod interrupt;
mod overview;
mod selector;

fn overview_actions(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    original: &Value,
    target: &Value,
) -> Result<()> {
    let revision = overview::cancel(ctx, original, target)?;

    checks.push(
        "Held native membership drag previews without writes; Escape retains exact source group",
    );
    overview::transfer(ctx, target, &revision)?;

    checks.push(
        "Valid Overview target release atomically adds captured native window to exact group",
    );
    overview::navigate(ctx)?;

    overview::commit(ctx, target)?;

    checks.push(
        "Real keyboard equivalent detaches to a new group through the same captured native intent",
    );
    Ok(())
}

fn selector_actions(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    target: &Value,
) -> Result<()> {
    selector::reveal(ctx)?;

    selector::transfer(ctx, target)?;

    selector::reveal_new(ctx)?;

    selector::create(ctx, target)?;

    checks.push("Real cross-surface held drag adds through recent selector and detaches through its New Group target");
    Ok(())
}

fn interruptions(
    ctx: &mut Context,
    checks: &mut Vec<&'static str>,
    original: &Value,
) -> Result<()> {
    interrupt::outside(ctx, original)?;

    interrupt::stale(ctx, original)?;

    checks.push("Outside release and an independent native revision change cancel without retargeting source");
    let source = interrupt::hide(ctx, original)?;

    interrupt::restore(ctx, original, &source)?;

    interrupt::lock(ctx, original)?;

    checks.push("Visible-workspace change and actual session lock cancel; native atomic guard rejects hidden-desktop \
        membership");
    interrupt::remove_output(ctx, original)?;

    checks.push("Output disconnect cancels and all original native window/PID identities survive every operation");
    Ok(())
}
