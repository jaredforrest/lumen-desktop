use super::*;

pub(super) fn fill(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window top-edge-overview disable")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(600.0, 0.0)?;
    fixture.collect(320)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit"),
        "Top-edge fill did not commit with overview disabled",
    )?;
    Ok(())
}

pub(super) fn overview(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window top-edge-overview enable")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(600.0, 0.0)?;
    fixture.collect(1000)?;
    fixture.release()?;
    require(
        fixture.subscriber.events[begin..].iter().any(|event| {
            flag(event, "lumen_drag_overview") && event["id"].as_i64() == Some(fixture.cid)
        }) && !fixture.phase(begin, "commit"),
        "Top-edge overview did not win dwell arbitration",
    )?;
    Ok(())
}

pub(super) fn overview_only(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window top-edge-fill disable")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(600.0, 0.0)?;
    fixture.collect(1000)?;
    fixture.release()?;
    require(
        fixture.subscriber.events[begin..]
            .iter()
            .any(|event| flag(event, "lumen_drag_overview"))
            && !fixture.phase(begin, "preview")
            && !fixture.phase(begin, "commit"),
        "Overview-only top edge was not exclusive",
    )?;
    Ok(())
}

pub(super) fn disabled(fixture: &mut Fixture<'_>) -> Result<()> {
    fixture.ipc("lumen_window top-edge-overview disable")?;
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(600.0, 0.0)?;
    fixture.collect(1000)?;
    fixture.release()?;
    require(
        !fixture.subscriber.events[begin..]
            .iter()
            .any(|event| flag(event, "lumen_drag_overview"))
            && !fixture.phase(begin, "preview")
            && !fixture.phase(begin, "commit"),
        "Disabled top-edge actions still fired",
    )?;
    fixture.ipc("lumen_window top-edge-fill enable")?;
    fixture.ipc("lumen_window top-edge-overview enable")?;
    Ok(())
}

pub(super) fn exercise(fixture: &mut Fixture<'_>) -> Result<()> {
    overview::fill(fixture)?;
    overview::overview(fixture)?;
    overview::overview_only(fixture)?;
    overview::disabled(fixture)?;
    Ok(())
}
