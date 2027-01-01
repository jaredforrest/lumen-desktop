use super::grid::{Layout, Profile};
use super::*;
pub(super) fn run(opt: Opt) -> Result<()> {
    let (mut f, provider_records, catalogue, symbols) = Fixture::new(opt)?;
    f.start()?;
    wait("catalogue count", || {
        Ok((f.state()?["items"]
            .as_array()
            .is_some_and(|v| v.len() == catalogue.len() * 3))
        .then_some(()))
    })?;
    let mut records = Vec::new();
    for scale in [1.0_f64, 1.25, 1.5, 2.0] {
        resolution(&f, scale)?;
        for dark in [false, true] {
            for style in ["auto", "default", "dark"] {
                let appearance = Profile { dark, style, scale };
                profile(&f, appearance, &mut records, &symbols)?;
            }
        }
    }
    check_logs(&f)?;
    let mut hashes = serde_json::Map::new();
    for path in &catalogue {
        hashes.insert(
            path.strip_prefix(&f.shell)?.display().to_string(),
            Value::String(sha(&fs::read(path)?)),
        );
    }
    let glyph_hash = sha(&fs::read(f.shell.join("SystemGlyph.qml"))?);
    let result = json!({"passed":true,"assets":f.opt.assets,"launcher":f.opt.launcher,"compositor":f.opt.sway,
            "scales":[1,1.25,1.5,2],"appearances":["light-auto","light-default","light-dark","dark-auto","dark-default",
                "dark-dark"],"cases":records,"catalogueCount":catalogue.len(),"symbolCount":symbols.len(),
            "symbolNames":symbols,"symbolSourceSha256":glyph_hash,
            "symbolSamples":records.iter().map(|v|v["symbols"].as_array().map_or(0,Vec::len)).sum::<usize>(),
            "iconSamples":records.iter().map(|v|v["icons"].as_array().map_or(0,Vec::len)).sum::<usize>(),
            "providerIsolation":provider_records,"fixtureSha256":sha(include_bytes!("main.rs")),
            "catalogueSha256":hashes});
    let path = f.opt.output.join("result.json");
    write_json(&path, &result)?;
    println!("{}", path.display());
    Ok(())
}
fn resolution(f: &Fixture, scale: f64) -> Result<()> {
    let resolution = format!(
        "output HEADLESS-1 resolution {}x{} scale {}",
        (1440.0 * scale) as i32,
        (1000.0 * scale) as i32,
        scale
    );
    let reply: Value = serde_json::from_str(&f.call("swaymsg", &[&resolution])?)?;
    require(
        reply
            .as_array()
            .ok_or("Sway response")?
            .iter()
            .all(|v| v["success"] == true),
        "output scale failed",
    )?;
    Ok(())
}
fn profile(
    f: &Fixture,
    profile: Profile<'_>,
    records: &mut Vec<Value>,
    symbols: &[String],
) -> Result<()> {
    let Profile { dark, style, scale } = profile;
    let name = format!(
        "{}-{}-{}",
        scale,
        if dark { "dark" } else { "light" },
        style
    );
    appearance(&f, dark, &style)?;
    check_shell(&f, &name, scale)?;
    let (box_, client) = show_grid(&f)?;
    let items = f.state()?["items"].as_array().ok_or("items")?.clone();
    let grid = f.opt.output.join(format!("{name}-grid.png"));
    let layout = Layout {
        box_: &box_,
        client: &client,
        profile,
    };
    let icons = wait("icon paint", || grid_painted(&f, &grid, &items, layout))?;
    let (capture, glyphs) = glyphs(&f, &name, symbols, layout)?;
    records.push(
        json!({"scale":scale,"dark":dark,"style":style,"icons":icons,"symbols":glyphs,"window":box_,
                "captures":[grid.file_name().unwrap().to_string_lossy(),
                capture.file_name().unwrap().to_string_lossy()]}),
    );
    f.grid("showGrid", &["false"])?;
    Ok(())
}
fn appearance(f: &Fixture, dark: bool, style: &str) -> Result<()> {
    f.appearance(dark, style)?;
    wait("appearance and icon readiness", || {
        let s = f.state()?;
        let ready = s["dark"] == dark
            && s["style"] == style
            && s["items"]
                .as_array()
                .is_some_and(|v| v.iter().all(|i| i["ready"] == true && i["failed"] == false));
        Ok(ready.then_some(()))
    })?;
    Ok(())
}
fn check_shell(f: &Fixture, name: &str, scale: f64) -> Result<()> {
    f.grid("showGrid", &["false"])?;
    f.ipc("menu", &[""])?;
    let dock = f.opt.output.join(format!("{name}-dock.png"));
    wait("Dock painting", || {
        Ok(painted(
            &f,
            &dock,
            Some([
                0,
                (820.0 * scale) as i32,
                (1440.0 * scale) as i32,
                (1000.0 * scale) as i32,
            ]),
        )?
        .then_some(()))
    })?;
    f.ipc("launcher", &[])?;
    pause(200);
    f.call("wtype", &["-M", "ctrl", "-k", "1", "-m", "ctrl"])?;
    let launcher = f.opt.output.join(format!("{name}-launcher.png"));
    wait("Launcher painting", || {
        Ok(painted(
            &f,
            &launcher,
            Some([
                (100.0 * scale) as i32,
                (80.0 * scale) as i32,
                (1340.0 * scale) as i32,
                (880.0 * scale) as i32,
            ]),
        )?
        .then_some(()))
    })?;
    Ok(())
}
fn show_grid(f: &Fixture) -> Result<(Value, Value)> {
    f.ipc("menu", &[""])?;
    f.grid("showGrid", &["true"])?;
    wait("Grid visibility", || {
        Ok((f.state()?["visible"] == true).then_some(()))
    })?;
    let window = wait("catalogue window", || {
        let tree: Value = serde_json::from_str(&f.call("swaymsg", &["-r", "-t", "get_tree"])?)?;
        Ok(find_window(&tree))
    })?;
    let box_ = window["rect"].clone();
    let client = window["window_rect"].clone();
    require(
        client["width"] == 1260 && client["height"] == 840,
        format!("wrong client size {window}"),
    )?;
    Ok((box_, client))
}
fn glyphs(
    f: &Fixture,
    name: &str,
    symbols: &[String],
    layout: Layout<'_>,
) -> Result<(PathBuf, Vec<Value>)> {
    f.grid("showSymbols", &[])?;
    wait("symbol readiness", || {
        let s = f.state()?;
        Ok((s["items"]
            .as_array()
            .is_some_and(|v| v.len() == symbols.len() * 3 && v.iter().all(|i| i["ready"] == true)))
        .then_some(()))
    })?;
    let items = f.state()?["items"].as_array().ok_or("symbols")?.clone();
    let capture = f.opt.output.join(format!("{name}-symbols.png"));
    let glyphs = wait("glyph paint", || grid_painted(&f, &capture, &items, layout))?;
    Ok((capture, glyphs))
}
fn check_logs(f: &Fixture) -> Result<()> {
    for log in ["shell.log", "grid.log"] {
        let contents = text(&f.opt.output.join(log))?;
        for bad in [
            "Failed to load configuration",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Cannot assign",
            "Error decoding",
            "Cannot open:",
        ] {
            require(!contents.contains(bad), format!("{log}: {bad}"))?;
        }
    }
    Ok(())
}
