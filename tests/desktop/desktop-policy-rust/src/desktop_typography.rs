//! Live desktop captions, layout persistence, and physical input at enlarged text.
use super::*;
use std::os::unix::fs::MetadataExt;

const NAMES: [&str; 4] = [
    "0 Private document.txt",
    "1 Private image.png",
    "2 Another private document.txt",
    "3 Another private image.png",
];

fn state(ctx: &Context) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("status", &[])?)?)
}

fn item(ctx: &Context, name: &str) -> Result<Value> {
    let target = path(&ctx.root.0.join("HOME/Desktop").join(name));
    state(ctx)?["items"]
        .as_array()
        .ok_or("Missing desktop items")?
        .iter()
        .find(|row| row["path"] == target)
        .cloned()
        .ok_or_else(|| fail(format!("Missing desktop item {name}")))
}

fn click(ctx: &mut Context, row: &Value) -> Result<()> {
    let rect = &row["rect"];
    let x = rect["x"].as_f64().ok_or("Missing desktop item x")?
        + rect["width"].as_f64().ok_or("Missing item width")? / 2.0;
    let y = rect["y"].as_f64().ok_or("Missing desktop item y")? + 25.0;
    ctx.move_pointer((x, y))?;
    ctx.press()?;
    ctx.release()?;
    Ok(())
}

pub fn prepare(ctx: &mut Context, palette: &Value) -> Result<()> {
    let desktop = ctx.root.0.join("HOME/Desktop");
    fs::create_dir(&desktop)?;
    for (index, name) in NAMES.iter().enumerate() {
        let target = desktop.join(name);
        if name.ends_with(".png") {
            ctx.call(
                "magick",
                &[
                    "-size",
                    "8x8",
                    &format!("xc:rgb({},{},{})", 20 + index * 20, 80, 120),
                    &path(&target),
                ],
            )?;
        } else {
            fs::write(target, format!("Disposable private desktop text {index}"))?;
        }
    }
    fs::write(
        ctx.root.0.join("XDG_CONFIG_HOME/user-dirs.dirs"),
        format!("XDG_DESKTOP_DIR=\"{}\"\n", desktop.display()),
    )?;
    ctx.vars.insert(
        "LUMEN_FIXTURE_PALETTES".into(),
        serde_json::to_string(palette)?,
    );
    let identities = NAMES
        .iter()
        .map(|name| {
            let facts = fs::metadata(desktop.join(name))?;
            Ok::<_, Box<dyn Error>>(format!("{}:{}", facts.dev(), facts.ino()))
        })
        .collect::<Result<Vec<_>>>()?;
    let positions = [[0.8, 0.2], [0.8, 0.7], [0.2, 0.2], [0.2, 0.7]];
    let layout = identities
        .iter()
        .zip(positions)
        .map(|(key, position)| (key.clone(), json!(position)))
        .collect::<serde_json::Map<_, _>>();
    let saved = ctx.input("lumen-desktop-layout", &json!({"action":"save","directory":desktop,"items":identities,"layout":{"grouping":"none","positions":layout}}))?;
    need(
        saved.get("error").is_none(),
        format!("Desktop arrangement setup failed: {saved}"),
    )?;
    Ok(())
}

mod captions;
mod interactions;
fn launch(ctx: &mut Context, qml: &str) -> Result<usize> {
    let shell = ctx.launch(
        "quickshell",
        &["-p", &qml],
        "desktop-typography-shell.log",
        false,
    )?;
    ctx.launch(
        "wtype",
        &["-s", "60000"],
        "desktop-typography-keyboard.log",
        false,
    )?;
    ctx.pointer_start()?;
    wait("desktop typography IPC", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    wait("four real desktop files", || {
        let row = state(ctx)?;
        Ok((row["listingComplete"] == true
            && row["count"] == 4
            && row["layout"]["positions"]
                .as_object()
                .is_some_and(|items| items.len() == 4))
        .then_some(()))
    })?;
    Ok(shell)
}
fn baseline(ctx: &Context, palette: &Value) -> Result<Value> {
    let baseline = state(ctx)?;
    need(
        baseline["items"].as_array().is_some_and(|items| {
            items
                .iter()
                .filter(|item| item["overflow"] == false)
                .all(|item| {
                    item["caption"]["resolvedFamily"]
                        .as_str()
                        .is_some_and(|font| !font.is_empty())
                        && (ctx.opt.font_config.is_none()
                            || item["caption"]["resolvedFamily"] == palette["font"])
                })
        }),
        "Desktop caption font missing",
    )?;
    Ok(baseline)
}
fn report(
    ctx: &Context,
    original: BTreeMap<String, String>,
    checks: &[Value],
    baseline: &Value,
    palette: &Value,
) -> Result<()> {
    for (name, digest) in original {
        need(
            hash(&ctx.root.0.join("HOME/Desktop").join(name))? == digest,
            "Desktop fixture file changed",
        )?;
    }
    let log = fs::read_to_string(ctx.opt.output.join("desktop-typography-shell.log"))?
        + &fs::read_to_string(ctx.opt.output.join("desktop-typography-shell-restart.log"))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load configuration",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("Desktop QML warning: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"baseline":baseline,"configuredFont":palette["font"]}),
    )?;
    println!(
        "PASS live desktop typography: {} size, mode, and scale cases",
        checks.len()
    );
    Ok(())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.vars
        .insert("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_CONTROLS".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "0".into());
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    let original = NAMES
        .iter()
        .map(|name| {
            Ok::<_, Box<dyn Error>>((
                (*name).to_owned(),
                hash(&ctx.root.0.join("HOME/Desktop").join(name))?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let qml = path(&ctx.qml);
    let shell = launch(ctx, &qml)?;
    let baseline = baseline(ctx, &palette)?;
    let mut checks = vec![interactions::spatial(ctx)?];
    let desktop = ctx.root.0.join("HOME/Desktop");
    checks.push(interactions::failed_listing(ctx, &baseline, &desktop)?);
    captions::check(ctx, &mut checks)?;
    checks.push(interactions::quick_look(ctx, &desktop)?);
    checks.push(interactions::stack(ctx)?);
    checks.push(interactions::restart(ctx, shell, &qml, &baseline)?);
    report(ctx, original, &checks, &baseline, &palette)
}
