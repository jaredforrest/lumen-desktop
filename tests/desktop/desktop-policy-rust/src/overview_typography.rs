//! Production Overview at enlarged text with physical search, focus, and dialog input.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("status", &[])?)?)
}

fn focused(ctx: &Context, name: &str) -> Result<Value> {
    wait(name, || {
        let row = state(ctx)?;
        Ok((row["focus"] == name
            || name == "card"
                && row["focus"]
                    .as_str()
                    .is_some_and(|v| v.starts_with("A private document")))
        .then_some(row))
    })
}

fn revealed(row: &Value) -> Result<()> {
    let rect = &row["rect"];
    let clip = &row["clipped"];
    let width = rect["width"]
        .as_f64()
        .ok_or("Missing Overview focus width")?;
    let height = rect["height"]
        .as_f64()
        .ok_or("Missing Overview focus height")?;
    let y = rect["y"].as_f64().ok_or("Missing Overview focus y")?;
    need(
        clip["width"].as_f64().ok_or("Missing clipped width")? >= width - 1.0
            && clip["height"].as_f64().ok_or("Missing clipped height")? >= height - 1.0
            && y >= -1.0
            && y + height <= row["height"].as_f64().ok_or("Missing Overview height")? + 1.0,
        format!("Overview focus not revealed: {row}"),
    )
}

mod paint;
use paint::painted;
mod controls;
fn actions(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    fs::read_to_string(path)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn configure(ctx: &mut Context) -> Result<()> {
    for (key, value) in [
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
        ("LUMEN_FIXTURE_OVERVIEW_NATIVE", "true"),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    ctx.vars.insert(
        "LUMEN_FIXTURE_PALETTES".into(),
        serde_json::to_string(&palette)?,
    );
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"textScale":1.5,"reduceMotion":true,"reduceTransparency":true}}),
    )?;
    save(
        &ctx.root.0.join("settings.json"),
        &json!({"search":{"historyEnabled":false},"clipboard":{"enabled":false}}),
    )?;
    ctx.vars.insert(
        "LUMEN_NIX_SETTINGS_ACTIVE".into(),
        path(&ctx.root.0.join("settings.json")),
    );
    Ok(())
}
fn launch(ctx: &mut Context) -> Result<(u32, PathBuf)> {
    let bin = ctx.root.0.join("bin");
    fs::create_dir(&bin)?;
    symlink(
        std::env::current_exe()?
            .parent()
            .ok_or("Fixture bin missing")?
            .join("overview_typography_provider"),
        bin.join("lumen-window-overview"),
    )?;
    symlink(
        std::env::current_exe()?
            .parent()
            .ok_or("Fixture bin missing")?
            .join("live_overlay_system_controls_stub"),
        bin.join("lumen-system-controls"),
    )?;
    let old_path = ctx.vars.get("PATH").cloned().unwrap_or_default();
    ctx.vars
        .insert("PATH".into(), format!("{}:{old_path}", bin.display()));
    let action_path = ctx.opt.output.join("overview-actions.jsonl");
    ctx.vars
        .insert("LUMEN_FIXTURE_OVERVIEW_ACTIONS".into(), path(&action_path));
    ctx.checked("output HEADLESS-1 resolution 1200x900")?;
    let qml = path(&ctx.qml);
    let shell = ctx.launch(
        "quickshell",
        &["-p", &qml],
        "overview-typography-shell.log",
        false,
    )?;
    ctx.launch(
        "wtype",
        &["-s", "60000"],
        "overview-typography-keyboard.log",
        false,
    )?;
    ctx.pointer_start()?;
    wait("Overview IPC", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    let shell_pid = ctx.children[shell].0.id();
    Ok((shell_pid, action_path))
}
pub fn run(ctx: &mut Context) -> Result<()> {
    configure(ctx)?;
    let (shell_pid, action_path) = launch(ctx)?;
    let mut checks = Vec::new();
    for small in [false, true] {
        for mode in ["light", "dark"] {
            checks.push(controls::search(ctx, &action_path, mode, small)?);
            checks.push(controls::footer(ctx, shell_pid, mode, small)?);
            if small {
                checks.push(controls::wheel(ctx, shell_pid, mode, small)?);
            }
            checks.push(controls::groups(ctx, shell_pid, mode, small)?);
        }
    }
    let log = fs::read_to_string(ctx.opt.output.join("overview-typography-shell.log"))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load configuration",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("Overview QML errors: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    println!(
        "PASS live Overview native typography: {} checks",
        checks.len()
    );
    Ok(())
}
