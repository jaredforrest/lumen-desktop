use super::*;

pub(super) fn open(t: &mut Test) -> Result<()> {
    t.start(&t.source)?;
    let state = t.state()?;
    ensure(
        state["result"]["type"] == "image",
        "Installed Quick Look did not open image",
    )?;
    ensure(
        state["result"]["resourcePath"] != s(&t.source),
        "Preview did not use immutable resource",
    )?;
    Ok(())
}

pub(super) fn check_runtime(t: &mut Test) -> Result<()> {
    let runtime = PathBuf::from(
        t.f.env
            .get("LUMEN_NOTIFICATION_HELPER")
            .ok_or("notification helper")?,
    )
    .parent()
    .ok_or("helper bin")?
    .parent()
    .ok_or("helper package")?
    .join("share/lumen-desktop/qt-wayland-runtime");
    if runtime.exists() {
        let root = fs::read_to_string(runtime)?.trim().to_owned();
        let maps = fs::read_to_string(format!("/proc/{}/maps", t.shell))?;
        let loaded = maps
            .lines()
            .filter(|v| v.contains("libQt6WaylandClient.so"))
            .collect::<Vec<_>>();
        ensure(
            !root.is_empty()
                && !loaded.is_empty()
                && loaded.into_iter().all(|v| {
                    v.split_whitespace()
                        .last()
                        .is_some_and(|p| p.starts_with(&root))
                }),
            "Qt Wayland runtime outside owned root",
        )?;
    }
    Ok(())
}

pub(super) fn cancel(t: &mut Test) -> Result<()> {
    t.begin()?;
    t.click("Add Rectangle")?;
    wait("rectangle stroke", 12, || {
        Ok((t.state()?["strokes"]
            .as_array()
            .is_some_and(|v| v.len() == 1))
        .then_some(()))
    })?;
    t.click("Cancel")?;
    wait("cancelled markup", 12, || {
        Ok((t.state()?["markup"] == false).then_some(()))
    })?;
    ensure(fs::read(&t.source)? == t.original, "Cancel changed source")?;
    t.check("Installed Quick Look menu, rectangle and Cancel preserve source");
    Ok(())
}

pub(super) fn dismiss_chooser(t: &mut Test) -> Result<()> {
    t.begin()?;
    t.click("Add Rectangle")?;
    t.f.capture(&t.f.out.join("editor.png"), &["-o", "HEADLESS-1"])?;
    t.chooser()?;
    t.keyboard.key(&["-k", "Escape"])?;
    wait("chooser cancellation preserves edits", 12, || {
        Ok((t.state()?["markup"] == true
            && t.state()?["strokes"]
                .as_array()
                .is_some_and(|v| v.len() == 1))
        .then_some(()))
    })?;
    t.check("Native chooser Cancel returns to existing annotations");
    Ok(())
}

pub(super) fn collision(t: &mut Test) -> Result<()> {
    let collision = t.source.with_file_name("collision.png");
    fs::write(&collision, b"untouched")?;
    t.save_path(&collision, false)?;
    wait("collision error", 12, || {
        Ok(
            (t.state()?["error"] == "That filename already exists; choose a new name")
                .then_some(()),
        )
    })?;
    ensure(
        fs::read(&collision)? == b"untouched" && t.state()?["markup"] == true,
        "Collision changed file or editor",
    )?;
    t.check("Existing destination stays byte identical after Save refusal");
    Ok(())
}

pub(super) fn save(t: &mut Test) -> Result<PathBuf> {
    let target = t.source.with_file_name("annotated-copy.png");
    t.save_path(&target, false)?;
    wait("confirmed markup copy", 12, || {
        Ok((target.exists() && t.state()?["markup"] == false).then_some(()))
    })?;
    ensure(fs::read(&t.source)? == t.original, "Save changed source")?;
    ensure(
        Raster::read(&target)?.pixel(32, 20) == [255, 59, 48],
        "Annotated pixel mismatch",
    )?;
    fs::copy(&target, t.f.out.join("annotated-copy.png"))?;
    t.check("Actual native Save writes annotated PNG pixel and preserves source bytes");
    Ok(target)
}

pub(super) fn changed_source(t: &mut Test) -> Result<()> {
    t.begin()?;
    t.draw_line()?;
    let replacement = t.source.with_file_name("replacement.png");
    Raster {
        width: 160,
        height: 100,
        pixels: [0, 0, 255].repeat(160 * 100),
    }
    .save(&replacement)?;
    fs::rename(&replacement, &t.source)?;
    let denied = t.source.with_file_name("replaced-denied.png");
    t.save_path(&denied, false)?;
    wait("changed original refusal", 12, || {
        Ok((t.state()?["error"] == "The selected file changed").then_some(()))
    })?;
    ensure(
        !denied.exists()
            && !fs::read_dir(t.f.root.path())?
                .filter_map(|v| v.ok())
                .any(|v| {
                    v.file_name()
                        .to_string_lossy()
                        .starts_with(".lumen-markup-")
                }),
        "Changed source produced output or partial file",
    )?;
    t.check("Actual freehand stroke cannot export after source replacement");
    Ok(())
}

pub(super) fn held_chooser(t: &mut Test) -> Result<PathBuf> {
    t.click("Cancel")?;
    let source = t.source.clone();
    t.start(&source)?;
    t.begin()?;
    t.click("Add Rectangle")?;
    let stale = source.with_file_name("stale-copy.png");
    t.save_path(&stale, true)?;
    let other = source.with_file_name("other.png");
    Raster {
        width: 160,
        height: 100,
        pixels: [0, 255, 0].repeat(160 * 100),
    }
    .save(&other)?;
    t.start(&other)?;
    wait("stale chooser retired", 12, || {
        Ok((t.state()?["markup"] == false
            && node(&t.f.tree()?, t.shell, "Save Annotated Copy").is_none())
        .then_some(()))
    })?;
    Ok(stale)
}

pub(super) fn verify_stale(t: &mut Test, stale: &std::path::Path) -> Result<()> {
    t.f.write(t.pointer, "r\n")?;
    pause(150);
    ensure(!stale.exists(), "Held Save retargeted fresh preview")?;
    t.begin()?;
    t.draw_line()?;
    t.click("Cancel")?;
    t.check("Held chooser Save release cannot retarget a new preview; fresh controls still work");
    Ok(())
}
