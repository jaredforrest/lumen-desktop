use super::*;

pub(super) fn leave(
    fixture: &mut Fixture<'_>,
    x: f64,
    y: f64,
    target: i32,
) -> Result<(Value, Value)> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(x, y)?;
    fixture.collect(320)?;
    let candidate = fixture.preview(begin)?;
    require(
        candidate["id"].as_i64() == Some(fixture.cid) && candidate["target"] == target,
        format!("Corner or side selected wrong target: {candidate}"),
    )?;
    fixture.to(600.0, 360.0)?;
    require(fixture.phase(begin, "leave"), "Corner leave event missing")?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "commit"),
        "Corner leave committed stale preview",
    )?;
    Ok((original, candidate))
}

pub(super) fn commit(
    fixture: &mut Fixture<'_>,
    other_id: i64,
    other_box: &Value,
    (x, y): (f64, f64),
    candidate: &Value,
) -> Result<()> {
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(x, y)?;
    fixture.collect(320)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit") && fixture.outer_rect()? == expected_rect(candidate),
        "Corner commit geometry differs from preview",
    )?;
    require(
        fixture.bystander_rect(other_id)? == *other_box,
        "Bystander moved during edge commit",
    )?;
    Ok(())
}

pub(super) fn restore(fixture: &mut Fixture<'_>, original: &Value) -> Result<()> {
    fixture.ipc(&format!("[con_id={}] lumen_window restore", fixture.cid))?;
    thread::sleep(Duration::from_millis(200));
    require(
        fixture.outer_rect()? == *original,
        "Corner restore lost original geometry",
    )?;
    Ok(())
}

pub(super) fn exercise(fixture: &mut Fixture<'_>, other_id: i64, other_box: &Value) -> Result<()> {
    for (x, y, target) in [
        (1279.5, 360.0, 2),
        (0.0, 0.0, 3),
        (1279.5, 0.0, 4),
        (0.0, 719.5, 5),
        (1279.5, 719.5, 6),
    ] {
        let (original, candidate) = corners::leave(fixture, x, y, target)?;
        corners::commit(fixture, other_id, other_box, (x, y), &candidate)?;
        corners::restore(fixture, &original)?;
    }
    Ok(())
}
