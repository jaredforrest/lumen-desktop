use super::*;
pub(super) fn check(fixture: &mut Fixture, helper: &str, old_frame: Value) -> Result<()> {
    let old_transport = restart(fixture, &helper)?;
    inject(fixture, old_frame, old_transport)?;
    fixture.children.stop(fixture.compositor)?;
    wait("disconnect fail closed", || {
        Ok((fixture.snapshot()?["lock"] == json!({"known":false,"locked":true})).then_some(()))
    })?;
    redacted(fixture)?;
    fixture.start_compositor("sway-reconnected.log")?;
    let held = lock(fixture)?;
    redacted(fixture)?;
    unlock(fixture, held)?;
    fixture.children.stop(fixture.compositor)?;
    Ok(())
}
fn restart(fixture: &mut Fixture, helper: &str) -> Result<Value> {
    let old_instance = fixture.snapshot()?["instance"].clone();
    let old_transport = ui(fixture)?["transport"].clone();
    fixture.children.stop(fixture.server)?;
    wait("cleared unavailable UI", || {
        let value = ui(fixture)?;
        Ok(
            (value["available"] == false && value["rows"].as_array().is_some_and(Vec::is_empty))
                .then_some(()),
        )
    })?;
    fixture.server = fixture.start("notifications-restarted.log", &helper, &["serve"], false)?;
    wait("fresh service", || {
        let value = fixture.snapshot()?;
        Ok((value["instance"] != old_instance && value["previewsVisible"] == true).then_some(()))
    })?;
    wait("fresh UI service", || {
        Ok((ui(fixture)?["instance"] == fixture.snapshot()?["instance"]).then_some(()))
    })?;
    Ok(old_transport)
}
fn inject(fixture: &mut Fixture, old_frame: Value, old_transport: Value) -> Result<()> {
    let current = ui(fixture)?;
    let mut stale = old_frame.clone();
    stale["transport"] = json!(old_transport.to_string().trim_matches('"'));
    stale["revision"] = json!(current["revision"].as_i64().ok_or("Missing revision")? + 100);
    fixture.ipc("notificationAudit", "inject", &[&stale.to_string()])?;
    let after = ui(fixture)?;
    require(
        after["available"] == true
            && after["instance"] == current["instance"]
            && after["revision"] == current["revision"]
            && after["rows"] == current["rows"],
        "Stale transport frame changed current UI",
    )?;
    Ok(())
}
