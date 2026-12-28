//! Native shared controls, constrained Calendar editor and hotplugged input at 150% text.
use super::physical_keyboard::Keyboard;
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("state", &[])?)?)
}
fn active(ctx: &Context) -> Result<Option<()>> {
    let row = state(ctx)?;
    Ok((row["active"] == true && row["scale"] == 1.5).then_some(()))
}
fn focused(ctx: &Context, name: &str) -> Result<()> {
    wait(name, || Ok((state(ctx)?["focus"] == name).then_some(())))
}
fn actions(path: &Path, provider: &str) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let trace = File::open(path)?;
    trace.lock_shared()?;
    std::io::read_to_string(trace)?
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map(|rows| {
            rows.into_iter()
                .filter(|row| row["provider"] == provider)
                .collect()
        })
        .map_err(Into::into)
}
fn bounded(row: &Value, rect: &Value) -> Result<()> {
    let (x, y, w, h) = (
        rect["x"].as_f64().ok_or("Missing x")?,
        rect["y"].as_f64().ok_or("Missing y")?,
        rect["width"].as_f64().ok_or("Missing width")?,
        rect["height"].as_f64().ok_or("Missing height")?,
    );
    need(
        x >= 0.0
            && y >= 0.0
            && w > 0.0
            && h > 0.0
            && x + w <= row["width"].as_f64().ok_or("Missing owner width")? + 1.0
            && y + h <= row["height"].as_f64().ok_or("Missing owner height")? + 1.0,
        format!("Control outside owner: {row}"),
    )
}
mod paint;
use paint::paint;
mod brightness;
mod forms;
mod reconnect;
fn configure(ctx: &mut Context) -> Result<PathBuf> {
    for (key, value) in [
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"textScale":1.5,"reduceMotion":true,"reduceTransparency":true}}),
    )?;
    let bin = ctx.root.0.join("bin");
    fs::create_dir(&bin)?;
    let executable = std::env::current_exe()?
        .parent()
        .ok_or("Fixture executable parent")?
        .to_path_buf();
    for (source, target) in [
        ("shared_control_audio_provider", "wpctl"),
        ("shared_control_calendar_provider", "lumen-calendar"),
        ("shared_control_display_provider", "lumen-system-controls"),
    ] {
        symlink(executable.join(source), bin.join(target))?;
    }
    let old = ctx.vars.get("PATH").cloned().unwrap_or_default();
    ctx.vars
        .insert("PATH".into(), format!("{}:{old}", bin.display()));
    let action_path = ctx.opt.output.join("provider-actions.jsonl");
    ctx.vars
        .insert("LUMEN_FIXTURE_SHARED_ACTIONS".into(), path(&action_path));
    ctx.vars.insert("WAYLAND_DEBUG".into(), "client".into());
    Ok(action_path)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let action_path = configure(ctx)?;
    let qml = path(&ctx.qml);
    let shell = ctx.launch(
        "quickshell",
        &["--no-duplicate", "-p", &qml],
        "shared-control-shell.log",
        false,
    )?;
    let pid = ctx.children[shell].0.id();
    let mut keyboard = Keyboard::start(ctx, "shared-control-keyboard.log")?;
    ctx.pointer_start()?;
    wait("shared control IPC", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    let mut cases = Vec::new();
    forms::audio(ctx, &mut keyboard, &action_path, &mut cases)?;
    forms::date(ctx, &mut keyboard, &mut cases)?;
    forms::return_cases(ctx, &mut keyboard, &mut cases)?;
    forms::editor(ctx, &mut keyboard, &action_path, pid, &mut cases)?;
    brightness::show(ctx, pid, &mut cases)?;
    brightness::dismiss(ctx, &mut keyboard, &mut cases)?;
    reconnect::finish(ctx, pid, keyboard, cases)
}
