use super::retired::*;
use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    let fixture = Fixture::new(options)?;
    let (captured, other, other_workspace) = targets(&fixture)?;
    let initial = capture(&fixture, captured)?;
    move_window(&fixture, other, captured, &other_workspace)?;
    let delayed = hold(&fixture, other)?;
    focus(&fixture, captured)?;
    reopen(&fixture, captured)?;
    let busy = disable(&fixture, captured)?;
    destroy(&fixture, captured)?;
    let stale = reject(&fixture, other, &other_workspace)?;
    let absent = missing(&fixture, captured)?;
    verify_absent(&fixture, other, &other_workspace)?;
    logs(&fixture)?;
    let result = json!({
        "passed": true, "capturedID": captured, "bystanderID": other,
        "initial": initial, "busyDisabled": busy, "delayedActivation": delayed,
        "staleRejected": stale, "absent": absent,
        "requests": fixture.requests()?, "responses": fixture.responses()?,
    });
    fs::write(
        fixture.output.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!(
        "PASS real overview captured identity, delayed stale snapshot and missing-target refusal"
    );
    Ok(())
}

fn targets(fixture: &Fixture) -> Result<(i64, i64, String)> {
    let source = fixture
        .window("overview-source")?
        .ok_or("Source window missing")?;
    let bystander = fixture
        .window("overview-bystander")?
        .ok_or("Bystander window missing")?;
    let captured = integer(&source, "id")?;
    let other = integer(&bystander, "id")?;
    let other_workspace = fixture
        .workspace(other)?
        .ok_or("Bystander workspace missing")?;
    Ok((captured, other, other_workspace))
}
fn capture(fixture: &Fixture, captured: i64) -> Result<Value> {
    fixture.sway(&format!(
        "[con_id={captured}] move container to workspace 2"
    ))?;
    wait("overview initially hidden", || {
        Ok((fixture.status()?["visible"] == false).then_some(()))
    })?;
    fixture.ipc("capture", &[&captured.to_string()])?;
    wait("captured overview target", || {
        let status = fixture.status()?;
        Ok((status["current"] == captured && status["busy"] == false).then_some(()))
    })?;
    let initial = fixture.status()?;
    require(
        initial["moveEnabled"] == true,
        format!("Move action unavailable for captured window: {initial}"),
    )?;
    Ok(initial)
}
fn move_window(
    fixture: &Fixture,
    other: i64,
    captured: i64,
    other_workspace: &String,
) -> Result<()> {
    // The production button targets the captured source, even after focus moves.
    fixture.sway(&format!("[con_id={other}] focus"))?;
    require(
        fixture.ipc("move", &[])?.trim() == "true",
        "Captured Move Window button refused",
    )?;
    wait("captured source moved to desktop 1", || {
        Ok((fixture.workspace(captured)?.as_deref() == Some("1")).then_some(()))
    })?;
    require(
        fixture.workspace(other)?.as_deref() == Some(other_workspace.as_str()),
        "Bystander workspace changed",
    )?;
    Ok(())
}
fn hold(fixture: &Fixture, other: i64) -> Result<Value> {
    // A held real status snapshot must delay focus without losing its ID.
    wait("overview worker idle", || {
        Ok((fixture.status()?["busy"] == false).then_some(()))
    })?;
    fixture.sway(&format!("[con_id={other}] focus"))?;
    fixture.touch("hold")?;
    fixture.ipc("activateAndRefresh", &[])?;
    wait("held real backend status", || {
        Ok(fixture.private.0.join("held").exists().then_some(()))
    })?;
    let delayed = fixture.status()?;
    require(
        delayed["busy"] == true && delayed["visible"] == false,
        format!("Delayed activation state differs: {delayed}"),
    )?;
    thread::sleep(Duration::from_millis(200));
    require(
        !fixture
            .requests()?
            .iter()
            .any(|row| row["action"] == "focus"),
        "Focus escaped before delayed status resolved",
    )?;
    Ok(delayed)
}
fn focus(fixture: &Fixture, captured: i64) -> Result<()> {
    fixture.touch("release")?;
    wait("delayed focus request for captured source", || {
        Ok(fixture
            .responses()?
            .iter()
            .any(|row| {
                row["request"]["action"] == "focus"
                    && row["request"]["id"] == captured
                    && row["reply"]["ok"] == true
            })
            .then_some(()))
    })?;
    require(
        fixture
            .window("overview-source")?
            .ok_or("Source disappeared early")?["focused"]
            == true,
        "Delayed activation focused the wrong window",
    )?;
    Ok(())
}
fn reopen(fixture: &Fixture, captured: i64) -> Result<()> {
    wait("overview worker idle after delayed focus", || {
        Ok((fixture.status()?["busy"] == false).then_some(()))
    })?;
    fixture.remove("hold")?;
    fixture.remove("release")?;
    fixture.remove("held")?;
    fixture.ipc("capture", &[&captured.to_string()])?;
    wait("captured overview reopened", || {
        let status = fixture.status()?;
        Ok((status["current"] == captured && status["busy"] == false).then_some(()))
    })?;
    Ok(())
}
