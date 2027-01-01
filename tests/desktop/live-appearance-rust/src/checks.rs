use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    let fixture = Fixture::new(options)?;
    let mut checks = Vec::new();
    for (name, title) in [
        ("help", "Desktop Help"),
        ("session", "Session Options"),
        ("remote", "Remote Desktop"),
        ("text", "Text Tools"),
        ("info", "File Info"),
        ("quick", "Quick Look"),
    ] {
        window(&fixture, name, title, &mut checks)?;
    }
    let log = fs::read_to_string(fixture.output.join("shell.log"))?;
    for marker in [
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
    ] {
        require(!log.contains(marker), format!("QML log contains {marker}"))?;
    }
    let result = json!({"passed":true,
        "scope":"Six owned windows kept mapped during light/dark/light atomic file updates; unchanged native identity \
            and geometry, painted palette freshness",
        "checks":checks});
    fs::write(
        fixture.output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    println!("PASS live appearance switching on six mapped owned windows");
    Ok(())
}
fn window(fixture: &Fixture, name: &str, title: &str, checks: &mut Vec<Value>) -> Result<()> {
    fixture.ipc("open", &[name])?;
    let original = wait("mapped owned window", || fixture.window(title))?;
    let identity = number(&original, "id")?;
    let rectangle = original["rect"].clone();
    let mapped = MappedWindow {
        name,
        title,
        identity,
        rectangle,
    };
    for (step, mode) in ["light", "dark", "light"].into_iter().enumerate() {
        let colors = fixture.theme(mode)?;
        wait("QML theme consumed atomic replacement", || {
            Ok((fixture.state()?["dark"] == (mode == "dark")).then_some(()))
        })?;
        let expected = pixel_set(&colors)?;
        let old = pixel_set(&fixture.palettes[if mode == "light" { "dark" } else { "light" }])?
            .difference(&expected)
            .copied()
            .collect::<HashSet<_>>();
        let check = paint(fixture, &mapped, step, mode, (&expected, &old))?;
        checks.push(check);
    }
    Ok(())
}
struct MappedWindow<'a> {
    name: &'a str,
    title: &'a str,
    identity: i64,
    rectangle: Value,
}
fn paint(
    fixture: &Fixture,
    mapped: &MappedWindow,
    step: usize,
    mode: &str,
    (expected, old): (&Palette, &Palette),
) -> Result<Value> {
    let MappedWindow {
        name,
        title,
        identity,
        ref rectangle,
    } = *mapped;
    let check = wait("fresh painted window palette", || {
        let current = fixture.window(title)?.ok_or("Owned window disappeared")?;
        require(
            number(&current, "id")? == identity && current["rect"] == *rectangle,
            "Theme update recreated or moved the window",
        )?;
        let path = fixture.output.join(format!("{name}-{step}-{mode}.png"));
        fixture.call("grim", &[path.to_str().ok_or("Screenshot path invalid")?])?;
        let (fresh, stale) = screenshot_fractions(&path, rectangle, expected, old)?;
        if fresh < 0.35 || stale > 0.02 {
            return Ok(None);
        }
        Ok(Some(
            json!({"surface":name,"mode":mode,"step":step,"windowId":identity,"rect":rectangle,
                    "palettePixelFraction":fresh,"stalePalettePixelFraction":stale}),
        ))
    })?;
    Ok(check)
}
