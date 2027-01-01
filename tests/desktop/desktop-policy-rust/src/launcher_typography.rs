//! Live launcher and switcher typography, physical input and captured intent.
use super::*;
use crate::physical_keyboard::Keyboard;

fn state(ctx: &Context) -> Result<Value> {
    ctx.ui()
}
fn ready(ctx: &Context, predicate: impl Fn(&Value) -> bool, label: &str) -> Result<Value> {
    wait(label, || {
        let row = state(ctx)?;
        Ok(predicate(&row).then_some(row))
    })
}
fn focus(ctx: &Context, label: &str) -> Result<Value> {
    ctx.ipc("focusLabel", &[label])?;
    let row = ready(
        ctx,
        |r| r["control"]["focus"] == true,
        "launcher focused control",
    )?;
    let rect = &row["control"]["rect"];
    let clip = &row["control"]["clipped"];
    need(
        clip["width"].as_f64().unwrap_or(0.)
            >= rect["width"].as_f64().unwrap_or(f64::INFINITY) - 1.
            && clip["height"].as_f64().unwrap_or(0.)
                >= rect["height"].as_f64().unwrap_or(f64::INFINITY) - 1.,
        format!("Launcher focus clipped: {row}"),
    )?;
    Ok(row)
}
fn configure(ctx: &Context, mode: &str, scale: &str) -> Result<()> {
    ctx.ipc("configure", &[mode, scale])?;
    Ok(())
}
fn open(ctx: &Context, value: &str) -> Result<()> {
    ctx.ipc("open", &[value])?;
    ready(
        ctx,
        |r| r["visible"] == true && r["windowActive"] == true,
        "launcher window active",
    )?;
    Ok(())
}
fn type_query(ctx: &Context, k: &mut Keyboard, query: &str, count: i64) -> Result<()> {
    wait("launcher search focus", || {
        Ok((ctx.ipc("focusTarget", &[])? == "true").then_some(()))
    })?;
    k.text(query)?;
    ready(
        ctx,
        |r| r["query"] == query && r["launcher"]["count"] == count,
        "physical launcher query",
    )?;
    Ok(())
}
fn target_point(row: &Value) -> Result<(f64, f64)> {
    let rect = &row["control"]["rect"];
    Ok((
        rect["x"].as_f64().ok_or("Target x")? + rect["width"].as_f64().ok_or("Target width")? / 2.,
        rect["y"].as_f64().ok_or("Target y")?
            + rect["height"].as_f64().ok_or("Target height")? / 2.,
    ))
}
mod paint;
mod preview;
mod selection;
mod switcher;
use paint::painted;
use preview::long_preview;
fn action(ctx: &Context, expected: Value) -> Result<()> {
    ready(
        ctx,
        |r| r["actions"] == expected,
        "captured launcher action",
    )?;
    Ok(())
}
fn no_action(ctx: &Context, k: &mut Keyboard) -> Result<()> {
    wait("launcher search restored", || {
        Ok((ctx.ipc("focusTarget", &[])? == "true").then_some(()))
    })?;
    k.text("z")?;
    ready(
        ctx,
        |r| r["query"] == "applicationz" && r["actions"].as_array().is_some_and(Vec::is_empty),
        "stale launcher action refused",
    )?;
    k.key("Escape")?;
    ready(ctx, |r| r["visible"] == false, "launcher escape")?;
    Ok(())
}
fn launch(ctx: &mut Context) -> Result<Value> {
    for (key, value) in [
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    ctx.vars.insert(
        "LUMEN_FIXTURE_PALETTES".into(),
        serde_json::to_string(&palette)?,
    );
    save(
        &ctx.root.0.join("settings.json"),
        &json!({"search":{"historyEnabled":false},"clipboard":{"enabled":false}}),
    )?;
    ctx.vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        path(&ctx.root.0.join("settings.json")),
    );
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"textScale":1.5,"reduceMotion":true,"reduceTransparency":true},
            "searchPreferences":{"disabledProviders":["clipboard"]}}),
    )?;
    ctx.checked("output HEADLESS-1 resolution 1200x900")?;
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "launcher-shell.log", false)?;
    Ok(palette)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let palette = launch(ctx)?;
    let mut keyboard = Keyboard::start(ctx, "launcher-keyboard.log")?;
    selection::attach_pointer(ctx)?;
    ready(
        ctx,
        |r| r["width"].as_i64().unwrap_or(0) > 0,
        "launcher IPC",
    )?;
    let mut checks = Vec::new();
    ctx.checked("output HEADLESS-1 resolution 480x360")?;
    for mode in ["light", "dark"] {
        checks.push(long_preview(ctx, &mut keyboard, mode)?);
    }
    for small in [false, true] {
        ctx.checked(if small {
            "output HEADLESS-1 resolution 480x360"
        } else {
            "output HEADLESS-1 resolution 1200x900"
        })?;
        for mode in ["light", "dark"] {
            run_mode(ctx, &mut keyboard, (mode, small), &palette, &mut checks)?;
        }
    }
    let log = fs::read_to_string(ctx.opt.output.join("launcher-shell.log"))?;
    need(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("Launcher QML errors: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,
        "scope":"Physical launcher and switcher selection, captured intents and painted labels in basic/effects \
            private compositors"}),
    )?;
    println!(
        "PASS launcher and switcher native typography: {} cases",
        checks.len()
    );
    Ok(())
}

fn run_mode(
    ctx: &mut Context,
    keyboard: &mut Keyboard,
    (mode, small): (&str, bool),
    palette: &Value,
    checks: &mut Vec<Value>,
) -> Result<()> {
    configure(ctx, mode, "1.5")?;
    checks.push(selection::list(ctx, keyboard, mode, small)?);
    checks.push(selection::preview(ctx, keyboard, mode, small)?);
    checks.push(selection::changed(ctx, keyboard, mode, small)?);
    checks.push(selection::removed(ctx, keyboard, mode, small)?);
    checks.push(selection::click(ctx, keyboard, mode, small)?);
    checks.push(selection::retarget(ctx, keyboard, mode, small)?);
    checks.push(selection::show_folder(ctx, keyboard, mode, small)?);
    keyboard.key("Escape")?;
    checks.push(switcher::check(ctx, keyboard, mode, small, palette)?);
    if small {
        checks.push(switcher::narrow(ctx, keyboard, mode, small)?);
    }
    Ok(())
}
