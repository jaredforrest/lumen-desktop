use super::*;

pub(super) fn observe(f: &mut Fixture) -> Result<(PathBuf, usize)> {
    let ticks = f.out.join("layout-events.jsonl");
    f.launch(
        "swaymsg",
        &["-r", "-m", "-t", "subscribe", "[\"tick\"]"],
        "layout-events.jsonl",
        false,
    )?;
    nap(200);
    let pointer_path = s(&f.pointer);
    let pointer = f.launch(
        &pointer_path,
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    nap(200);
    f.ipc("seat seat0 cursor set 200 100")?;
    f.children.write(pointer, "m -140 -84\n")?;
    nap(300);
    Ok((ticks, pointer))
}

pub(super) fn events(f: &mut Fixture, original: &Value, ticks: &std::path::Path) -> Result<()> {
    let mut payloads = Vec::new();
    for line in fs::read_to_string(ticks)?
        .lines()
        .filter(|line| line.starts_with('{'))
    {
        if let Ok(event) = serde_json::from_str::<Value>(line) {
            if let Some(payload) = event["payload"]
                .as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
            {
                payloads.push(payload)
            }
        }
    }
    ensure(
        payloads
            .iter()
            .any(|p| p["lumen_layout"] == 1 && p["id"] == original["id"]),
        format!("Green hover lacked scoped layout event: {payloads:?}"),
    )?;
    f.ipc("seat seat0 cursor set 200 100")?;
    println!(
        "PASS: native half/quarter layouts are idempotent, original placement restores, green hover emits scoped event."
    );
    Ok(())
}

pub(super) fn margins(f: &mut Fixture, pointer: usize) -> Result<()> {
    f.ipc("lumen_window margins enable")?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window left")?;
    let margined = f.named("Frame Test")?;
    ensure(
        number(&margined["rect"], "x")? == 8 && number(&margined["rect"], "width")? == 628,
        format!("Margins: {}", margined["rect"]),
    )?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window restore")?;
    f.ipc("lumen_window margins disable")?;
    f.ipc("seat seat0 cursor set 110 16")?;
    f.children.write(pointer, "m 0 0\np\nr\np\nr\n")?;
    nap(300);
    ensure(
        truth(&f.named("Frame Test")?["lumen_state"], "filled"),
        "Double click failed to fill",
    )?;
    f.ipc("[title=\"^Frame Test$\"] lumen_window restore")?;
    println!("PASS: optional layout margins and native titlebar double-click Fill work.");
    Ok(())
}
