//! Live Folder Stack actions, captured file identity, and owned directory handoff.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    ctx.ui()
}
fn ipc(ctx: &Context, method: &str, args: &[&str]) -> Result<String> {
    ctx.ipc(method, args)
}
fn point(ctx: &Context, name: &str) -> Result<Value> {
    Ok(serde_json::from_str(&ipc(ctx, "point", &[name])?)?)
}
fn records(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for line in fs::read_to_string(path)?.lines() {
        result.extend(serde_json::from_str::<Vec<Value>>(line)?);
    }
    Ok(result)
}
fn show(ctx: &Context, folder: &Path, presentation: &str) -> Result<Value> {
    let folder = path(folder);
    ipc(ctx, "presentFolder", &[&folder, presentation])?;
    wait("Folder Stack listing", || {
        let row = state(ctx)?;
        Ok((row["visible"] == true
            && row["listing"] == false
            && row["folder"] == folder
            && !row["facts"].is_null())
        .then_some(row))
    })
}
fn focus(ctx: &Context, method: &str, name: &str) -> Result<()> {
    let args = if method == "focusControl" {
        vec![name]
    } else {
        vec![]
    };
    need(
        ipc(ctx, method, &args)? == "true",
        format!("Missing stack focus {name}"),
    )?;
    wait("Folder Stack focused control", || {
        Ok((point(ctx, name)?["active"] == true).then_some(()))
    })
}
fn center(row: &Value) -> Result<(f64, f64)> {
    Ok((
        row["x"].as_f64().ok_or("Missing point x")?
            + row["width"].as_f64().ok_or("Missing point width")? / 2.0,
        row["y"].as_f64().ok_or("Missing point y")?
            + row["height"].as_f64().ok_or("Missing point height")? / 2.0,
    ))
}
fn press(ctx: &mut Context, name: &str) -> Result<()> {
    let row = point(ctx, name)?;
    need(
        row["width"].as_f64().is_some_and(|v| v > 0.0)
            && row["height"].as_f64().is_some_and(|v| v > 0.0),
        "Empty stack target",
    )?;
    ctx.move_pointer(center(&row)?)?;
    wait("Folder Stack hover", || {
        Ok((point(ctx, name)?["hovered"] == true).then_some(()))
    })?;
    ctx.press()?;
    wait("Folder Stack press", || {
        Ok((point(ctx, name)?["down"] == true).then_some(()))
    })
}
mod setup;
use setup::*;
mod directory;
mod listing;
mod selection;
fn finish(ctx: &Context, checks: &[&str], opened: &Path) -> Result<()> {
    let log = fs::read_to_string(ctx.opt.output.join("folder-stack-shell.log"))?;
    need(
        !["ReferenceError", "TypeError", "binding loop"]
            .iter()
            .any(|marker| log.contains(marker)),
        format!("Folder Stack QML error: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"dispatches":records(&opened)?,
        "liveSocketUnchanged":ctx.original_socket == env::var("SWAYSOCK").ok()}),
    )?;
    println!("PASS Folder Stack native: {} checks", checks.len());
    Ok(())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    configure(ctx)?;
    let paths = prepare(ctx)?;
    start(ctx)?;

    let mut checks = initial_listing(ctx, &paths)?;
    checks.push(selection::file(ctx, &paths.alpha, &paths.opened)?);
    checks.push(selection::replaced(
        ctx,
        &paths.alpha,
        &paths.docs,
        &paths.opened,
    )?);
    checks.push(selection::reload(
        ctx,
        &paths.alpha,
        &paths.docs,
        &paths.opened,
    )?);
    checks.push(selection::held(
        ctx,
        &paths.alpha,
        &paths.docs,
        &paths.opened,
    )?);
    checks.push(selection::symlink(
        ctx,
        &paths.docs,
        &paths.opened,
        &paths.link,
    )?);
    checks.push(directory::replaced(ctx, &paths.docs, &paths.child)?);
    checks.push(directory::fresh(ctx, &paths.docs, &paths.child)?);
    checks.push(directory::grid(ctx, &paths.huge)?);
    checks.push(directory::recover(ctx, &paths.huge)?);
    finish(ctx, &checks, &paths.opened)
}
fn initial_listing(ctx: &mut Context, paths: &Folders) -> Result<Vec<&'static str>> {
    let mut checks = Vec::new();
    checks.push(listing::empty_folder(ctx, &paths.empty)?);
    checks.push(listing::mixed(ctx, &paths.docs)?);
    checks.push(listing::sort(ctx, &paths.docs)?);
    checks.push(listing::presentation(ctx)?);
    checks.push(listing::retire_popup(ctx, &paths.docs, &paths.empty)?);
    Ok(checks)
}
