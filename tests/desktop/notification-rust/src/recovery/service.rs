use super::*;
pub(super) fn check(
    fixture: &mut Fixture,
    checks: &mut Vec<&'static str>,
    saved_layout: &Value,
) -> Result<()> {
    let third_log = pause_service(fixture, &saved_layout)?;
    checks.push("Stopped server times out without freezing owned controls; queued expired action is rejected after \
        resume and transport reconnects");
    restart(fixture, &saved_layout)?;
    history(fixture, &third_log)?;
    checks.push("Service SIGKILL recovers retained history with fresh service identity and no revived producer action \
        authority");
    Ok(())
}
fn pause_service(fixture: &mut Fixture, saved_layout: &Value) -> Result<PathBuf> {
    let (_third, third_log) = producer_process(fixture, "Service restart action", 3)?;
    wait("third row", || {
        Ok((ui(fixture)?["rows"][0]["summary"] == "Service restart action").then_some(()))
    })?;
    fixture.children.signal(fixture.server, libc::SIGSTOP);
    activate(fixture)?;
    wait("stopped service unavailable", || {
        Ok(unavailable(fixture)?.then_some(()))
    })?;
    probe(fixture, &saved_layout)?;
    fixture.children.signal(fixture.server, libc::SIGCONT);
    wait("service resumed", || {
        Ok(
            (available(fixture)? && ui(fixture)?["rows"][0]["summary"] == "Service restart action")
                .then_some(()),
        )
    })?;
    require(
        actions(&third_log)?.is_empty(),
        "Resumed service replayed action",
    )?;
    Ok(third_log)
}
fn restart(fixture: &mut Fixture, saved_layout: &Value) -> Result<()> {
    let old_instance = fixture.snapshot()?["instance"].clone();
    crash(fixture, fixture.server)?;
    wait("service death unavailable", || {
        Ok(unavailable(fixture)?.then_some(()))
    })?;
    probe(fixture, &saved_layout)?;
    let helper = fixture
        .vars
        .get("LUMEN_NOTIFICATION_HELPER")
        .ok_or("Missing helper")?
        .clone();
    fixture.server = fixture.start("notifications-restart.log", &helper, &["serve"], false)?;
    wait("new service identity", || {
        let state = fixture.snapshot()?;
        Ok((state["instance"] != old_instance
            && state["lock"] == json!({"known":true,"locked":false}))
        .then_some(()))
    })?;
    wait("new service UI", || {
        Ok(
            (available(fixture)? && ui(fixture)?["instance"] == fixture.snapshot()?["instance"])
                .then_some(()),
        )
    })?;
    Ok(())
}
fn history(fixture: &mut Fixture, third_log: &Path) -> Result<()> {
    let state = ui(fixture)?;
    require(
        state["rows"]
            .as_array()
            .ok_or("Missing rows")?
            .iter()
            .all(|row| {
                row["actions"].as_array().is_some_and(Vec::is_empty) && row["active"] == false
            }),
        "Revived producer authority",
    )?;
    require(
        state["rows"]
            .as_array()
            .ok_or("Missing rows")?
            .iter()
            .any(|row| row["summary"] == "Service restart action"),
        "Retained history lost",
    )?;
    activate(fixture)?;
    pause(200);
    require(
        actions(&third_log)?.is_empty(),
        "Retired producer dispatched action",
    )?;
    Ok(())
}
