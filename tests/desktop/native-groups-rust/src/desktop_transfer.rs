//! Actual production Overview offers and the captured native transfer protocol.
use super::*;
pub(super) use evidence::{capture, command, frame, location, owner, stable};
use evidence::{native_window, ready};
use lumen_spaces::transfer;
pub(super) fn point(ctx: &Context, name: &str) -> Result<(f64, f64)> {
    let row: Value = serde_json::from_str(&ctx.ipc("geometry", &[name])?)?;
    ensure(
        row["enabled"] == true,
        "Native transfer control unavailable",
    )?;
    let o = owner(ctx)?;
    Ok((
        o["rect"]["x"].as_f64().ok_or("Owner x")?
            + row["x"].as_f64().ok_or("Control x")?
            + row["width"].as_f64().ok_or("Control width")? * 0.5,
        o["rect"]["y"].as_f64().ok_or("Owner y")?
            + row["y"].as_f64().ok_or("Control y")?
            + row["height"].as_f64().ok_or("Control height")? * 0.5,
    ))
}
fn record_press(ctx: &Context) -> Result<()> {
    let count = ctx.ui()?["drag"]["commits"]
        .as_u64()
        .ok_or("Commit count")?;
    save(
        &ctx.opt
            .output
            .join(format!("gesture-{count}-press-tree.json")),
        &ctx.native("get_tree")?,
    )?;
    save(
        &ctx.opt
            .output
            .join(format!("gesture-{count}-press-ui.json")),
        &ctx.ui()?,
    )
}

fn begin(ctx: &mut Context) -> Result<()> {
    // Overview disables the handle during a status refresh. Begin after one
    // completes so the captured press survives until the drag threshold.
    let prior = ctx.ipc("refreshCount", &[])?;
    wait("Overview status refresh before handle press", || {
        Ok((ctx.ipc("refreshCount", &[])? != prior).then_some(()))
    })?;
    ctx.ipc("reveal", &[])?;
    record_press(ctx)?;
    let name = format!("desktop-window-drag-{}", ctx.captured[1]["id"]);
    let p = point(ctx, &name)?;
    ctx.move_pointer(p.0, p.1)?;
    ctx.press()?;
    wait("actual desktop handle captured the pointer press", || {
        Ok((ctx.ipc("handleCaptured", &[&name])? == "true").then_some(()))
    })?;
    ctx.move_pointer(p.0 + 14., p.1 + 2.)?;
    wait("actual owned native desktop offer", || {
        Ok((ctx.ui()?["drag"]["active"] == true).then_some(()))
    })
}
fn drop_on(ctx: &mut Context, desktop: &Value) -> Result<()> {
    let count = ctx.ui()?["drag"]["commits"]
        .as_u64()
        .ok_or("Commit count")?;
    save(
        &ctx.opt
            .output
            .join(format!("gesture-{count}-drop-tree.json")),
        &ctx.native("get_tree")?,
    )?;
    save(
        &ctx.opt.output.join(format!("gesture-{count}-drop-ui.json")),
        &ctx.ui()?,
    )?;
    let p = point(
        ctx,
        &format!(
            "desktop-{}",
            desktop["logicalId"].as_str().ok_or("Logical desktop ID")?
        ),
    )?;
    ctx.move_pointer(p.0, p.1)?;
    ctx.release()
}
pub(super) fn apply_role_refusal(
    ctx: &Context,
    source: &Value,
    destination: &Value,
    label: &str,
) -> Result<()> {
    let tree = stable(ctx)?;
    ensure(
        transfer::source(&tree, &source["id"]).is_err(),
        "Typed backend offered unsupported source",
    )?;
    let wire = transfer::packet(&transfer::snapshot(&tree)?, source, destination)?;
    command(ctx, &wire, false, label)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let mut checks = Vec::new();
    let id = ctx.captured[1]["id"].clone();
    let (destination, initial) = scenarios::overview(ctx, &mut checks, &id)?;
    let (source, old_width, old_height) = scenarios::stale(ctx, &mut checks, &id)?;
    let client = scenarios::family(ctx, &mut checks, &id)?;
    scenarios::modal(
        ctx,
        &mut checks,
        (&id, &source),
        (old_width, old_height),
        client,
    )?;
    scenarios::groups(ctx, &mut checks, &id)?;
    destinations::slots(ctx, &mut checks, &id, &initial)?;
    let original_source = destinations::files(ctx, &mut checks, &destination)?;
    scenarios::replacement(
        ctx,
        &mut checks,
        (&id, &destination),
        client,
        original_source,
    )?;
    ctx.result(&checks)
}
pub fn unsupported(ctx: &mut Context) -> Result<()> {
    legacy::capabilities(ctx)?;
    legacy::disabled(ctx)?;
    let (output, reply, before, after) = legacy::attempt(ctx)?;
    legacy::reject(&before, &output, &reply, &after)?;
    ctx.result(&["Guard-disabled or display-policy-disabled provider advertises no transfer capability and produces no \
        capture","Actual production Overview disables unsupported transfer and unknown native command changes \
        no state"])
}
mod destinations;
mod evidence;
mod family;
mod files;
mod groups;
mod legacy;
mod modal;
mod overview;
mod replace;
mod scenarios;
mod slots;
mod stale;

#[derive(Clone, Copy)]
struct FamilyChange<'a> {
    root_before: &'a Value,
    child_before: &'a Value,
    root_after: &'a Value,
    child_after: &'a Value,
}
