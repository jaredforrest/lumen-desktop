use super::*;
pub(super) fn disable(fixture: &Fixture, captured: i64) -> Result<Value> {
    // Retire the captured window while an old backend snapshot is held.
    fixture.touch("hold")?;
    fixture.ipc("refresh", &[])?;
    wait("old backend snapshot held", || {
        Ok(fixture.private.0.join("held").exists().then_some(()))
    })?;
    fixture.ipc("capture", &[&captured.to_string()])?;
    let busy = fixture.status()?;
    require(
        busy["busy"] == true,
        format!("Overview did not become busy: {busy}"),
    )?;
    for key in [
        "moveEnabled",
        "assignEnabled",
        "orderEnabled",
        "outputEnabled",
        "desktopEnabled",
    ] {
        require(
            busy[key] == false,
            format!("Stale snapshot left {key} enabled: {busy}"),
        )?;
    }
    require(
        fixture.ipc("move", &[])?.trim() == "false",
        "Busy overview allowed move",
    )?;
    fixture.ipc("activate", &[])?;
    require(
        fixture.status()?["visible"] == true,
        "Overview did not remain visible during retirement",
    )?;
    Ok(busy)
}
pub(super) fn destroy(fixture: &Fixture, captured: i64) -> Result<()> {
    fixture.sway(&format!("[con_id={captured}] kill"))?;
    wait("captured source destroyed", || {
        Ok(fixture.window("overview-source")?.is_none().then_some(()))
    })?;
    fixture.touch("release")?;
    wait("old snapshot processed after source destruction", || {
        let status = fixture.status()?;
        Ok((status["current"] == captured && status["busy"] == false).then_some(()))
    })?;
    thread::sleep(Duration::from_millis(150));
    require(
        fixture.ipc("move", &[])?.trim() == "true",
        "Retired target was not sent to backend for explicit refusal",
    )?;
    Ok(())
}
pub(super) fn reject(fixture: &Fixture, other: i64, other_workspace: &String) -> Result<Value> {
    wait("retired move refused by backend", || {
        Ok(fixture
            .responses()?
            .iter()
            .any(|row| {
                row["request"]["action"] == "move"
                    && row["reply"]["error"] == "This window is no longer available"
            })
            .then_some(()))
    })?;
    require(
        fixture.workspace(other)?.as_deref() == Some(other_workspace.as_str()),
        "Bystander moved after stale action",
    )?;
    let stale = fixture.status()?;
    Ok(stale)
}
pub(super) fn missing(fixture: &Fixture, captured: i64) -> Result<Value> {
    fixture.remove("hold")?;
    fixture.ipc("refresh", &[])?;
    wait("missing target status", || {
        let status = fixture.status()?;
        Ok((status["current"].is_null()
            && status["error"] == "The dragged window is no longer available")
            .then_some(()))
    })?;
    let absent = fixture.status()?;
    require(
        absent["dragged"] == captured && absent["selected"] == -1 && absent["moveEnabled"] == false,
        format!("Missing target retained action authority: {absent}"),
    )?;
    wait("overview worker idle after missing target", || {
        Ok((fixture.status()?["busy"] == false).then_some(()))
    })?;
    Ok(absent)
}
pub(super) fn verify_absent(fixture: &Fixture, other: i64, other_workspace: &String) -> Result<()> {
    let before = fixture
        .requests()?
        .into_iter()
        .filter(|row| row["action"] == "move" || row["action"] == "focus")
        .collect::<Vec<_>>();
    require(
        fixture.ipc("move", &[])?.trim() == "false",
        "Missing target allowed move",
    )?;
    fixture.ipc("activate", &[])?;
    thread::sleep(Duration::from_millis(200));
    let after = fixture
        .requests()?
        .into_iter()
        .filter(|row| row["action"] == "move" || row["action"] == "focus")
        .collect::<Vec<_>>();
    require(
        after == before,
        "Missing target sent another move or focus request",
    )?;
    require(
        fixture.workspace(other)?.as_deref() == Some(other_workspace.as_str()),
        "Bystander workspace changed after missing target",
    )?;
    Ok(())
}
pub(super) fn logs(fixture: &Fixture) -> Result<()> {
    fixture.call(
        "grim",
        &[fixture
            .output
            .join("missing-captured-window.png")
            .to_str()
            .ok_or("Screenshot path invalid")?],
    )?;
    let log = fs::read_to_string(fixture.output.join("overview.log"))?;
    for problem in [
        " WARN ",
        " ERROR ",
        "TypeError:",
        "ReferenceError:",
        "Failed to load",
    ] {
        require(
            !log.contains(problem),
            format!("QML log contains {problem}"),
        )?;
    }
    Ok(())
}
