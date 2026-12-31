use crate::{Context, Result, ensure, fail, integer, truth, wait};
use serde_json::Value;
const FIRST: &str = "HEADLESS-1";
const SECOND: &str = "HEADLESS-2";
fn surface(ctx: &Context, output: &str) -> Result<Value> {
    ctx.surface(output)?
        .ok_or_else(|| fail(format!("Missing selector surface {output}")))
}
fn point(ctx: &Context, output: &str, name: &str) -> Result<(f64, f64)> {
    let value: Value = serde_json::from_str(&ctx.ipc("geometry", &[output, name])?)?;
    let n = |key: &str| {
        value[key]
            .as_f64()
            .ok_or_else(|| fail(format!("Missing {key} in {value}")))
    };
    Ok((n("x")? + n("width")? * 0.5, n("y")? + n("height")? * 0.5))
}
fn shortcut(ctx: &Context) -> Result<()> {
    ctx.key(&[
        "-M", "logo", "-M", "ctrl", "-k", "g", "-m", "ctrl", "-m", "logo",
    ])
}
fn group_selected(ctx: &Context, id: &Value) -> Result<bool> {
    Ok(ctx.groups()?["groups"]
        .as_array()
        .ok_or("Groups missing")?
        .iter()
        .find(|group| group["id"] == *id)
        .is_some_and(|group| truth(&group["selected"])))
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let out = ctx.opt.output.clone();
    let (initial, initial_h2) = initialize(ctx)?;
    let mut checks = vec![
        "Mode off has no selector; enabled mode starts concealed; pointer edge reveal/leave changes no native \
            membership and is output/visible-desktop scoped",
    ];
    keyboard_selection(ctx, &initial, &initial_h2)?;
    checks.push("Real configured keyboard shortcut previews, Escape cancels and Return selects an exact group without \
        touching another output");
    pointer_selection(ctx)?;
    checks.push("Real held row press/Escape cancels; pointer release commits captured group only");
    workspace_changes(ctx, &initial_h2)?;
    checks.push("Visible-workspace change cancels and native scope guard rejects stale cross-desktop activation; \
        output disconnect removes its keyboard surface");
    interruptions(ctx)?;
    checks.push(
        "Actual native lock and observer disconnect close panels and release keyboard; unlock remains concealed");
    let log = std::fs::read_to_string(out.join("selector.log"))?;
    ensure(
        !log.contains(" WARN") && !log.contains(" ERROR"),
        "Selector emitted warnings",
    )?;
    ctx.result(&checks)?;
    println!("PASS recent-group selector native UI");
    Ok(())
}
mod keyboard;
mod pointer;
mod scope;
mod startup;

fn initialize(ctx: &mut Context) -> Result<(Value, Value)> {
    startup::disabled(ctx)?;

    startup::enable(ctx)?;

    let initial = ctx.groups()?["revision"].clone();
    let initial_h2 = ctx.group(3)?["id"].clone();
    startup::reveal(ctx, &initial)?;

    startup::verify_surface(ctx, &initial_h2)?;

    startup::leave(ctx, &initial)?;

    Ok((initial, initial_h2))
}

fn keyboard_selection(ctx: &mut Context, initial: &Value, initial_h2: &Value) -> Result<()> {
    keyboard::cancel(ctx, initial)?;

    keyboard::outside(ctx, initial)?;

    keyboard::commit(ctx, initial_h2)?;

    Ok(())
}

fn pointer_selection(ctx: &mut Context) -> Result<()> {
    let target = pointer::target(ctx)?;

    let before = pointer::cancel(ctx, &target)?;

    pointer::commit(ctx, &target, &before)?;

    Ok(())
}

fn workspace_changes(ctx: &mut Context, initial_h2: &Value) -> Result<()> {
    let (old, gid) = scope::replace_workspace(ctx)?;

    scope::verify_workspace(ctx, &old, &gid)?;

    scope::second_output(ctx, initial_h2)?;

    scope::remove_output(ctx)?;

    Ok(())
}

fn interruptions(ctx: &mut Context) -> Result<()> {
    let index = scope::lock(ctx)?;

    scope::unlock(ctx, index)?;

    scope::observer_lost(ctx)?;

    Ok(())
}
