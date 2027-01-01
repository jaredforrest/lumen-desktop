use super::*;
use std::os::unix::fs::MetadataExt;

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
    let saved = ctx.input(
        "lumen-desktop-layout",
        &json!({"action":"save","directory":desktop,
        "items":identities,"layout":{"grouping":"none","positions":layout}}),
    )?;
    need(
        saved.get("error").is_none(),
        format!("Desktop arrangement setup failed: {saved}"),
    )?;
    Ok(())
}
