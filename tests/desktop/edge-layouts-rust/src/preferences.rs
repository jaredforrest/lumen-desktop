use super::*;

pub(super) fn escape(fixture: &mut Fixture<'_>) -> Result<()> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(300)?;
    call(
        &fixture.options.keyboard,
        &["-k", "Escape"],
        &fixture.values,
    )?;
    fixture.collect(120)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "cancel")
            && !fixture.phase(begin, "commit")
            && fixture.outer_rect()? == original,
        "Escape did not cancel edge drag",
    )?;
    Ok(())
}

pub(super) fn disabled(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window edge-tiling disable")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(350)?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "preview") && !fixture.phase(begin, "commit"),
        "Disabled edge tiling still previewed",
    )?;
    fixture.ipc("lumen_window edge-tiling enable")?;
    Ok(())
}

pub(super) fn alt(fixture: &mut Fixture<'_>) -> Result<()> {
    // Held Alt broadens edge activation; disabling the option removes that path.
    fixture.start()?;
    let keyboard = fixture.children.launch(
        &fixture.options.keyboard,
        &["-M", "alt", "-s", "1200", "-m", "alt"],
        &fixture.values,
        &fixture.options.output.join("option.log"),
        false,
    )?;
    thread::sleep(Duration::from_millis(200));
    let begin = fixture.event_count();
    fixture.to(20.0, 360.0)?;
    require(
        fixture.phase(begin, "preview"),
        "Held Alt did not broaden edge preview",
    )?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit"),
        "Held Alt did not commit layout",
    )?;
    fixture.children.wait_exit(keyboard)?;
    Ok(())
}

pub(super) fn modifier(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window option-tiling disable")?;
    fixture.start()?;
    let keyboard = fixture.children.launch(
        &fixture.options.keyboard,
        &["-M", "alt", "-s", "1200", "-m", "alt"],
        &fixture.values,
        &fixture.options.output.join("option-off.log"),
        false,
    )?;
    thread::sleep(Duration::from_millis(200));
    let begin = fixture.event_count();
    fixture.to(20.0, 360.0)?;
    fixture.collect(350)?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "preview"),
        "Disabled Alt tiling still previewed",
    )?;
    fixture.children.wait_exit(keyboard)?;
    fixture.ipc("lumen_window option-tiling enable")?;
    Ok(())
}

pub(super) fn second_output(fixture: &mut Fixture<'_>) -> Result<Value> {
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(2279.5, 400.0)?;
    fixture.collect(320)?;
    let second = fixture.preview(begin)?;
    fixture.release()?;
    require(
        fixture.outer_rect()? == expected_rect(&second)
            && i(&second, "x")? >= 1280
            && i(&second, "height")? <= 800,
        "Second-output layout ignored its workarea",
    )?;
    Ok(second)
}

pub(super) fn gap(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window tile-gap 16")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(320)?;
    let gap = fixture.preview(begin)?;
    require(i(&gap, "x")? == 16, "Configurable gap missing from preview")?;
    fixture.release()?;
    fixture.ipc("lumen_window tile-gap 8")?;
    Ok(())
}

pub(super) fn modifiers(fixture: &mut Fixture<'_>) -> Result<()> {
    preferences::escape(fixture)?;
    preferences::disabled(fixture)?;
    preferences::alt(fixture)?;
    preferences::modifier(fixture)?;
    Ok(())
}
