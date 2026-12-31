use super::*;

pub(super) fn restore(f: &mut Fixture, sleeper: &str) -> Result<BTreeMap<String, Value>> {
    f.launch(
        "foot",
        &["--title=Tiled A", sleeper, "--sleep"],
        "tile-a.log",
        false,
    )?;
    f.wait_named("Tiled A")?;
    f.launch(
        "foot",
        &["--title=Tiled B", sleeper, "--sleep"],
        "tile-b.log",
        false,
    )?;
    f.wait_named("Tiled B")?;
    let before = rects(&f.leaves()?);
    f.ipc("[title=\"^Tiled A$\"] lumen_window minimize")?;
    f.ipc("[title=\"^Tiled A$\"] scratchpad show")?;
    ensure(
        rects(&f.leaves()?) == before,
        "Tiled sibling placements changed after minimize/restore",
    )?;
    Ok(before)
}

pub(super) fn hide(f: &mut Fixture) -> Result<()> {
    f.ipc("[title=\"^Tiled A$\"] lumen_window minimize")?;
    f.ipc("[title=\"^Tiled [AB]$\"] lumen_window hide")?;
    let hidden = named_map(&f.leaves()?);
    ensure(
        truth(&hidden["Tiled A"]["lumen_state"], "minimised")
            && truth(&hidden["Tiled A"]["lumen_state"], "hidden"),
        "Tiled A hide lost minimization",
    )?;
    ensure(
        !truth(&hidden["Tiled B"]["lumen_state"], "minimised")
            && truth(&hidden["Tiled B"]["lumen_state"], "hidden"),
        "Tiled B hide state incorrect",
    )?;
    Ok(())
}

pub(super) fn unhide(f: &mut Fixture) -> Result<Value> {
    f.ipc("[title=\"^Tiled [AB]$\"] lumen_window unhide")?;
    let shown = named_map(&f.leaves()?);
    ensure(
        shown["Tiled A"]["scratchpad_state"] != "none"
            && truth(&shown["Tiled A"]["lumen_state"], "minimised"),
        "Tiled A unhide state incorrect",
    )?;
    ensure(
        shown["Tiled B"]["scratchpad_state"] == "none"
            && !truth(&shown["Tiled B"]["lumen_state"], "hidden"),
        "Tiled B unhide state incorrect",
    )?;
    let desktop_before = shown["Tiled B"]["rect"].clone();
    Ok(desktop_before)
}

pub(super) fn show_desktop(f: &mut Fixture, desktop_before: &Value) -> Result<()> {
    f.ipc("lumen_window show-desktop-on")?;
    let desktop = named_map(&f.leaves()?);
    ensure(
        truth(&desktop["Tiled B"]["lumen_state"], "desktop_hidden")
            && !truth(&desktop["Tiled B"]["lumen_state"], "minimised"),
        "Desktop reveal lost Tiled B state",
    )?;
    ensure(
        truth(&desktop["Tiled A"]["lumen_state"], "minimised")
            && !truth(&desktop["Tiled A"]["lumen_state"], "desktop_hidden"),
        "Desktop reveal lost Tiled A state",
    )?;
    f.ipc("lumen_window show-desktop-on")?;
    f.ipc("lumen_window show-desktop-off")?;
    f.ipc("lumen_window show-desktop-off")?;
    let desktop = named_map(&f.leaves()?);
    ensure(
        desktop["Tiled B"]["rect"] == *desktop_before
            && !truth(&desktop["Tiled B"]["lumen_state"], "desktop_hidden")
            && truth(&desktop["Tiled A"]["lumen_state"], "minimised"),
        "Desktop reveal idempotence failed",
    )?;
    Ok(())
}

pub(super) fn restore_focus(f: &mut Fixture) -> Result<()> {
    f.ipc("lumen_window show-desktop-on")?;
    f.ipc("[title=\"^Tiled B$\"] scratchpad show")?;
    ensure(
        !truth(&f.named("Tiled B")?["lumen_state"], "desktop_hidden"),
        "Tiled B activation did not reveal desktop",
    )?;
    f.ipc("[title=\"^Tiled B$\"] lumen_window fullscreen")?;
    f.ipc("lumen_window show-desktop-on")?;
    f.ipc("lumen_window show-desktop-off")?;
    ensure(
        number(&f.named("Tiled B")?, "fullscreen_mode")? != 0,
        "Fullscreen lost during desktop reveal",
    )?;
    f.ipc("[title=\"^Tiled B$\"] lumen_window fullscreen")?;
    Ok(())
}

pub(super) fn new_window(f: &mut Fixture, sleeper: &str) -> Result<()> {
    f.ipc("lumen_window show-desktop-on")?;
    f.launch(
        "foot",
        &["--title=Desktop Reveal New", sleeper, "--sleep"],
        "desktop-new.log",
        false,
    )?;
    f.wait_named("Desktop Reveal New")?;
    ensure(
        !truth(&f.named("Tiled B")?["lumen_state"], "desktop_hidden"),
        "New app failed to reveal desktop",
    )?;
    f.ipc("[title=\"^Desktop Reveal New$\"] lumen_window close")?;
    println!(
        "PASS: reversible desktop reveal preserves minimisation/fullscreen; activation and new app windows restore the \
            desktop."
    );
    Ok(())
}
