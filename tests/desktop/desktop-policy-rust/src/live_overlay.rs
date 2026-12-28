//! Live palette and material changes on production owned overlays.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("status", &[])?)?)
}

fn color(value: &Value) -> Result<[i32; 3]> {
    let text = value.as_str().ok_or("Missing palette color")?;
    need(
        text.len() == 7 && text.starts_with('#'),
        "Invalid palette color",
    )?;
    Ok([
        i32::from_str_radix(&text[1..3], 16)?,
        i32::from_str_radix(&text[3..5], 16)?,
        i32::from_str_radix(&text[5..7], 16)?,
    ])
}

mod appearance;
mod controls;
fn launch(ctx: &mut Context) -> Result<Value> {
    // This corpus pins Qt's software scenegraph and exercises its opaque fallback.
    // Do not inherit effects capabilities observed from the caller's desktop.
    ctx.vars
        .insert("LUMEN_COMPOSITOR_EFFECTS".into(), "0".into());
    ctx.vars
        .insert("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_CONTROLS".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "0".into());
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NEARBY_SHARING_PROVIDER".into(), "".into());
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"mode":"light","reduceMotion":true,"reduceTransparency":false},
        "searchPreferences":{"disabledProviders":["files","clipboard"]}}),
    )?;
    let bin = ctx.root.0.join("bin");
    fs::create_dir(&bin)?;
    let stub = env::current_exe()?.with_file_name("live_overlay_overview_stub");
    symlink(&stub, bin.join("lumen-window-overview"))?;
    symlink(
        env::current_exe()?.with_file_name("live_overlay_system_controls_stub"),
        bin.join("lumen-system-controls"),
    )?;
    let old_path = ctx.vars.get("PATH").cloned().unwrap_or_default();
    ctx.vars
        .insert("PATH".into(), format!("{}:{old_path}", bin.display()));
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "live-overlay-shell.log", false)?;
    ctx.launch(
        "wtype",
        &["-s", "60000"],
        "live-overlay-keyboard.log",
        false,
    )?;
    wait("live overlay IPC", || Ok(state(ctx).ok().map(|_| ())))?;
    Ok(palette)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let palette = launch(ctx)?;
    let mut checks = Vec::new();
    for family in [
        "launcher",
        "switcher",
        "overview",
        "controls",
        "notifications",
    ] {
        controls::open(ctx, family)?;
        appearance::check(ctx, family, &palette, &mut checks)?;
        controls::close(ctx, family, &mut checks)?;
    }
    let log = fs::read_to_string(ctx.opt.output.join("live-overlay-shell.log"))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load configuration",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("Overlay QML warning: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    println!("PASS live appearance across five overlay families");
    Ok(())
}
fn counts(ctx: &Context, image: &Path, colors: &[[i32; 3]]) -> Result<Vec<usize>> {
    let histogram = ctx.call(
        "magick",
        &[&path(image), "-format", "%c", "histogram:info:"],
    )?;
    let mut totals = vec![0usize; colors.len()];
    for line in histogram.lines() {
        let Some((count, rest)) = line.trim().split_once(':') else {
            continue;
        };
        let Some((_, tuple)) = rest.split_once('(') else {
            continue;
        };
        let Some((tuple, _)) = tuple.split_once(')') else {
            continue;
        };
        let channels = tuple
            .split(',')
            .take(3)
            .map(|v| v.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if channels.len() != 3 {
            continue;
        }
        let count = count.trim().parse::<usize>()?;
        for (index, target) in colors.iter().enumerate() {
            if channels
                .iter()
                .zip(target)
                .all(|(actual, expected)| (actual - expected).abs() <= 2)
            {
                totals[index] += count;
            }
        }
    }
    Ok(totals)
}
