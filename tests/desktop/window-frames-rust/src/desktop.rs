use super::*;

pub(super) fn second_output(f: &mut Fixture, sleeper: &str) -> Result<String> {
    f.ipc("create_output")?;
    let outputs: Value = serde_json::from_str(&f.call("swaymsg", &["-t", "get_outputs", "-r"])?)?;
    let second = outputs
        .as_array()
        .and_then(|all| all.iter().find(|v| v["name"] != "HEADLESS-1"))
        .and_then(|v| v["name"].as_str())
        .ok_or("Second output missing")?
        .to_owned();
    f.ipc(&format!("output {second} position 1280 0"))?;
    f.ipc(&format!("focus output {second}"))?;
    f.launch(
        "foot",
        &["--title=Desktop Second Display", sleeper, "--sleep"],
        "desktop-second.log",
        false,
    )?;
    f.wait_named("Desktop Second Display")?;
    f.ipc("focus output HEADLESS-1")?;
    Ok(second)
}

pub(super) fn hide(f: &mut Fixture) -> Result<BTreeMap<String, Value>> {
    let visible_before = f
        .leaves()?
        .into_iter()
        .filter(|n| n["name"] == "Tiled B" || n["name"] == "Desktop Second Display")
        .map(|n| (n["name"].as_str().unwrap().to_owned(), n["rect"].clone()))
        .collect::<BTreeMap<_, _>>();
    f.ipc("lumen_window show-desktop-on")?;
    let visible = named_map(&f.leaves()?);
    ensure(
        visible_before
            .keys()
            .all(|name| truth(&visible[name]["lumen_state"], "desktop_hidden")),
        "Two-output reveal failed",
    )?;
    Ok(visible_before)
}

pub(super) fn show(
    f: &mut Fixture,
    second: &str,
    visible_before: &BTreeMap<String, Value>,
) -> Result<()> {
    f.ipc("lumen_window show-desktop-off")?;
    let visible = named_map(&f.leaves()?);
    ensure(
        visible_before.iter().all(|(name, rect)| {
            !truth(&visible[name]["lumen_state"], "desktop_hidden")
                && visible[name]["rect"] == *rect
        }),
        "Two-output restore failed",
    )?;
    f.ipc("[title=\"^Desktop Second Display$\"] lumen_window close")?;
    f.ipc(&format!("output {second} disable"))?;
    f.ipc("focus output HEADLESS-1")?;
    println!("PASS: desktop reveal restores visible windows independently on two outputs.");
    Ok(())
}

pub(super) fn hide_request(f: &mut Fixture) -> Result<()> {
    f.ipc("lumen_window show-desktop-on")?;
    f.ipc("[title=\"^Tiled B$\"] lumen_window hide")?;
    f.ipc("lumen_window show-desktop-off")?;
    let changed = f.named("Tiled B")?;
    ensure(
        truth(&changed["lumen_state"], "hidden")
            && !truth(&changed["lumen_state"], "desktop_hidden")
            && changed["scratchpad_state"] != "none",
        "Hide during desktop reveal failed",
    )?;
    f.ipc("[title=\"^Tiled B$\"] lumen_window unhide")?;
    Ok(())
}

pub(super) fn minimize_request(f: &mut Fixture) -> Result<()> {
    f.ipc("lumen_window show-desktop-on")?;
    f.ipc("[title=\"^Tiled B$\"] lumen_window minimize")?;
    f.ipc("lumen_window show-desktop-off")?;
    let changed = f.named("Tiled B")?;
    ensure(
        truth(&changed["lumen_state"], "minimised")
            && !truth(&changed["lumen_state"], "desktop_hidden")
            && changed["scratchpad_state"] != "none",
        "Minimize during desktop reveal failed",
    )?;
    f.ipc("[title=\"^Tiled B$\"] scratchpad show")?;
    println!(
        "PASS: hide/minimise requests during desktop reveal persist after reveal restoration."
    );
    Ok(())
}

pub(super) fn restore(f: &mut Fixture, before: &BTreeMap<String, Value>) -> Result<()> {
    f.ipc("[title=\"^Tiled A$\"] scratchpad show")?;
    ensure(
        rects(&f.leaves()?) == *before,
        "Original tiled placements not restored",
    )?;
    f.ipc("[title=\"^Tiled [AB]$\"] lumen_window close")?;
    wait("tiled close", || Ok(f.leaves()?.is_empty().then_some(())))?;
    println!("PASS: hide/unhide keeps independent minimisation and original placements.");
    println!("PASS: minimizing one tiled sibling restores both placements.");
    Ok(())
}
