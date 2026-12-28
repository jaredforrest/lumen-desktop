//! Physical semantic controls across palette and contrast settings.
use super::*;

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("state", &[])?)?)
}

fn launch(ctx: &mut Context) -> Result<(Value, Value)> {
    ctx.vars
        .insert("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_CONTROLS".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "0".into());
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    let qml = path(&ctx.qml);
    ctx.launch(
        "quickshell",
        &["-p", &qml],
        "semantic-state-shell.log",
        false,
    )?;
    ctx.launch(
        "wtype",
        &["-s", "60000"],
        "semantic-state-keyboard.log",
        false,
    )?;
    ctx.pointer_start()?;
    wait("native semantic window", || {
        Ok(find_node(&ctx.tree()?, |node| {
            node["name"] == "Private semantic states" && node["visible"] == true
        }))
    })?;
    wait("semantic state ready", || {
        Ok((state(ctx)?["visible"] == true).then_some(()))
    })?;
    let initial = state(ctx)?;
    Ok((palette, initial))
}
fn appearance(ctx: &Context, palette: &Value, mode: &str, contrast: bool) -> Result<()> {
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette[mode],
            "preferences":{"reduceMotion":true,"reduceTransparency":true,"increaseContrast":contrast}}),
    )?;
    wait("semantic appearance", || {
        Ok(
            (state(ctx)?["dark"] == (mode == "dark") && state(ctx)?["contrast"] == contrast)
                .then_some(()),
        )
    })?;
    Ok(())
}
mod controls;
use controls::check_controls;
pub fn run(ctx: &mut Context) -> Result<()> {
    let (palette, initial) = launch(ctx)?;
    let mut checks = Vec::new();
    for (mode, contrast) in [
        ("light", false),
        ("light", true),
        ("dark", false),
        ("dark", true),
    ] {
        appearance(ctx, &palette, mode, contrast)?;
        check_controls(ctx)?;
        let row = state(ctx)?;
        need(
            row["rect"] == initial["rect"],
            "Semantic native window changed size",
        )?;
        let capture = format!("semantic-{mode}-{contrast}.png");
        ctx.picture(&capture)?;
        checks.push(json!({"mode":mode,"contrast":contrast,"state":row,"capture":capture}));
    }
    let log = fs::read_to_string(ctx.opt.output.join("semantic-state-shell.log"))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load configuration",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("Semantic QML warning: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    println!("PASS native semantic controls across four appearance cases");
    Ok(())
}
