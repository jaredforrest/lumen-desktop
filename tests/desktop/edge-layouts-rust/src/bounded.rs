use super::*;

pub(super) fn tile(fixture: &mut Fixture<'_>, original: &Value) -> Result<()> {
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(2279.5, 400.0)?;
    fixture.collect(320)?;
    fixture.release()?;
    require(
        fixture.phase(begin, "commit"),
        "Bounded client rejected valid second-output tile",
    )?;
    fixture.ipc(&format!("[con_id={}] lumen_window restore", fixture.cid))?;
    thread::sleep(Duration::from_millis(200));
    require(
        fixture.outer_rect()? == *original,
        "Bounded client restore lost original geometry",
    )?;
    Ok(())
}

pub(super) fn command(fixture: &mut Fixture<'_>) -> Result<(Value, Value, Value, Value)> {
    fixture.ipc(&format!(
        "[con_id={}] move container to output HEADLESS-2",
        fixture.cid
    ))?;
    thread::sleep(Duration::from_millis(200));
    let before = fixture.required()?;
    let saved = fixture.outer_rect()?;
    let response = fixture.ipc(&format!("[con_id={}] lumen_window left", fixture.cid))?;
    thread::sleep(Duration::from_millis(200));
    let after = fixture.required()?;
    Ok((before, saved, response, after))
}

pub(super) fn verify(
    fixture: &mut Fixture<'_>,
    before: &Value,
    saved: &Value,
    response: &Value,
    after: &Value,
) -> Result<()> {
    require(
        response
            .as_array()
            .is_some_and(|rows| rows.len() == 1 && rows[0]["success"] == true)
            && fixture.outer_rect()? != *saved
            && i(&fixture.outer_rect()?, "x")? >= 1280
            && i(&after["window_rect"], "width")? <= 500
            && after["id"] == before["id"]
            && after["pid"] == before["pid"],
        "Bounded explicit left did not tile exact client on narrower output",
    )?;
    Ok(())
}

pub(super) fn restore(
    fixture: &mut Fixture<'_>,
    before: &Value,
    saved: &Value,
    response: &Value,
    after: &Value,
) -> Result<()> {
    fixture.ipc(&format!("[con_id={}] lumen_window restore", fixture.cid))?;
    thread::sleep(Duration::from_millis(200));
    let restored = fixture.required()?;
    require(
        fixture.outer_rect()? == *saved
            && restored["id"] == before["id"]
            && restored["pid"] == before["pid"],
        "Bounded explicit left restore lost exact placement or owner",
    )?;
    fs::write(
        fixture
            .options
            .output
            .join("constraint-bounded-left-command.json"),
        serde_json::to_vec_pretty(
            &json!({"response":response,"before":before,"after":after,"restored":restored}),
        )?,
    )?;
    Ok(())
}
