use super::*;

pub(super) fn preview(fixture: &mut Fixture<'_>) -> Result<(Value, usize, Value)> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(320)?;
    require(
        fixture.phase(begin, "preview"),
        "Left-edge preview event missing",
    )?;
    let preview = fixture.preview(begin)?;
    require(
        preview["id"].as_i64() == Some(fixture.cid) && preview["target"] == 1,
        "Preview targeted wrong window or side",
    )?;
    Ok((original, begin, preview))
}

pub(super) fn leave(
    fixture: &mut Fixture<'_>,
    original: &Value,
    begin: usize,
    preview: &Value,
) -> Result<()> {
    if fixture.options.quickshell.is_some() {
        require(
            i(preview, "y")? >= 40 && i(preview, "height")? <= 680,
            "Bar margin absent from preview",
        )?;
    }
    require(
        fixture.outer_rect()?["width"] == original["width"],
        "Preview resized client before release",
    )?;
    fixture.screenshot("preview.png")?;
    fixture.to(100.0, 360.0)?;
    require(
        fixture.phase(begin, "leave"),
        "Leaving edge did not clear preview",
    )?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "commit"),
        "Released outside edge committed layout",
    )?;
    Ok(())
}

pub(super) fn commit(fixture: &mut Fixture<'_>, preview: &Value) -> Result<()> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(300)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit"),
        "Valid edge release did not commit",
    )?;
    require(
        fixture.outer_rect()? == expected_rect(preview),
        "Committed geometry differs from preview",
    )?;
    fixture.ipc(&format!("[con_id={}] lumen_window restore", fixture.cid))?;
    thread::sleep(Duration::from_millis(150));
    require(
        fixture.outer_rect()? == original,
        "Restore lost pre-drag geometry",
    )?;
    Ok(())
}

pub(super) fn bystander(fixture: &mut Fixture<'_>) -> Result<(i64, Value)> {
    fixture.children.launch(
        &fixture.foot,
        &[
            "-o",
            "resize-by-cells=no",
            "--app-id=edge-bystander",
            "sleep",
            "180",
        ],
        &fixture.values,
        &fixture.options.output.join("bystander.log"),
        false,
    )?;
    let bystander = wait("bystander window", || fixture.app("edge-bystander"))?;
    let other_id = id(&bystander)?;
    fixture.ipc(
        &format!("[con_id={other_id}] floating enable, resize set 240 px 180 px, move absolute position 800 px 400 px"))
        ?;
    thread::sleep(Duration::from_millis(200));
    let other_box = fixture.bystander_rect(other_id)?;
    Ok((other_id, other_box))
}
