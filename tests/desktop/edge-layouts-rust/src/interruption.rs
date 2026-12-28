use super::*;

pub(super) fn lock(fixture: &mut Fixture<'_>) -> Result<()> {
    let original = fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(320)?;
    let locker = fixture.children.launch(
        &fixture.options.lock,
        &[],
        &fixture.values,
        &fixture.options.output.join("lock.log"),
        true,
    )?;
    fixture.collect(300)?;
    require(
        fixture.phase(begin, "cancel"),
        "Session lock did not cancel pending edge drag",
    )?;
    fixture.children.send(locker, "u")?;
    fixture.children.wait_exit(locker)?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "commit") && fixture.outer_rect()? == original,
        "Late release committed after session lock",
    )?;
    Ok(())
}

pub(super) fn close(fixture: &mut Fixture<'_>, other_id: i64, other_box: &Value) -> Result<()> {
    fixture.start()?;
    let begin = fixture.event_count();
    fixture.to(0.0, 360.0)?;
    fixture.collect(320)?;
    fixture.ipc(&format!("[con_id={}] kill", fixture.cid))?;
    wait("captured subject closure", || {
        Ok(fixture.window()?.is_none().then_some(()))
    })?;
    fixture.release()?;
    require(
        !fixture.phase(begin, "commit") && fixture.bystander_rect(other_id)? == *other_box,
        "Closed target retargeted commit onto bystander",
    )?;
    require(
        fixture.sway(&["-t", "get_version"])?["native_edge_tiling"] == true,
        "Native edge tiling capability disappeared",
    )?;
    Ok(())
}
