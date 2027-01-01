use super::*;

pub(super) fn restart_observer(
    f: &mut Fixture,
    witness: &Value,
    second: &Value,
    owner: usize,
) -> Result<()> {
    f.ipc("windowMruAudit", "restartObserver", &[])?;
    wait_true("observer outage", || Ok(state(f)?["available"] == false))?;
    wait_true("observer recovers exact backing window", || {
        Ok(state(f)?["available"] == true)
    })?;
    same_capture(witness, &capture(f, second, f.processes[owner].0.id())?)?;
    recovery_evidence(f, "observer-reopened")?;
    Ok(())
}

pub(super) fn restart_shell(
    f: &mut Fixture,
    ShellClients {
        desktop,
        owner,
        other,
    }: ShellClients,
    qml: &std::path::Path,
    (second, witness): (&Value, &Value),
) -> Result<usize> {
    f.stop(desktop)?;
    recovery_evidence(f, "shell-stopped")?;
    require(
        f.processes[owner].alive()? && f.processes[other].alive()?,
        "Shell restart exited native clients",
    )?;
    let restarted_desktop = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop-restarted.log",
    )?;
    wait_true("new shell native observer ready", || {
        Ok(state(f)?["available"] == true)
    })?;
    same_capture(witness, &capture(f, second, f.processes[owner].0.id())?)?;
    save(
        &f.options.output.join("window-mru-recovered.json"),
        &state(f)?,
    )?;
    Ok(restarted_desktop)
}

pub(super) fn physical_commit(f: &mut Fixture, second: &Value) -> Result<()> {
    select(f)?;
    physical(f, "Return")?;
    // This is the actual old title-only path's baseline: either duplicate title
    // must never substitute for the exact second native MRU surface.
    wait_true(
        "physical switcher chooses exact second native MRU after restart",
        || {
            save(
                &f.options.output.join("native-focus-after-commit.json"),
                &f.tree()?,
            )?;
            Ok(focused(f)?["id"] == *second)
        },
    )?;
    Ok(())
}

pub(super) fn overlap(f: &mut Fixture, other_id: &Value) -> Result<(u64, Value)> {
    focus(f, other_id)?;
    wait_true("initial physical native reply completed", || {
        Ok(state(f)?["switcher"]["phase"] == "committed")
    })?;
    wait_true("observed native source before overlapping decision", || {
        Ok(state(f)?["nativeFocused"]["conId"] == *other_id)
    })?;
    select(f)?;
    let serial = state(f)?["nativeSerial"]
        .as_u64()
        .ok_or("Native request serial missing")?;
    let overlap: Value =
        serde_json::from_str(&f.ipc("windowMruAudit", "overlappingCommitBegin", &[])?)?;
    save(
        &f.options
            .output
            .join("window-mru-overlapping-invocations.json"),
        &overlap,
    )?;
    Ok((serial, overlap))
}

pub(super) fn verify_overlap(overlap: &Value, other_id: &Value, second: &Value) -> Result<u64> {
    let before = &overlap["before"];
    let after = &overlap["after"];
    let commits = before["commits"].as_u64().ok_or("Overlap commit count")?;
    require(
        before["visible"] == true
            && before["key"] == APP
            && before["nativeCapture"]["conId"] == *second,
        "Overlap probe did not capture exact target application/window",
    )?;
    require(
        overlap["committed"]["phase"] == "pending"
            && after["phase"] == "pending"
            && after["visible"] == false
            && after["key"] == before["key"]
            && after["nativeCapture"] == before["nativeCapture"]
            && after["commits"] == commits
            && overlap["sourceBefore"] == overlap["sourceAfter"]
            && overlap["sourceBefore"]["conId"] == *other_id,
        "New begin replaced a pending invocation target or source",
    )?;
    Ok(commits)
}

pub(super) fn verify_dispatch(
    f: &mut Fixture,
    second: &Value,
    serial: u64,
    commits: u64,
) -> Result<()> {
    wait_true(
        "single exact native dispatch survives overlapping begin",
        || {
            let value = state(f)?;
            Ok(focused(f)?["id"] == *second
                && value["nativeSerial"] == serial + 1
                && value["switcher"]["phase"] == "committed"
                && value["switcher"]["commits"] == commits + 1)
        },
    )?;
    picker(f, "commit")?;
    let completed = state(f)?;
    require(
        completed["nativeSerial"] == serial + 1 && completed["switcher"]["commits"] == commits + 1,
        "A closed invocation dispatched a duplicate native commit",
    )?;
    Ok(())
}

pub(super) fn fresh_preview(f: &mut Fixture, second: &Value) -> Result<()> {
    let fresh = picker(f, "begin")?;
    require(
        fresh["visible"] == true && fresh["phase"] == "preview",
        "Completed native decision prevented a fresh preview",
    )?;
    physical(f, "Escape")?;
    wait_true(
        "fresh preview after completed native dispatch closes",
        || Ok(state(f)?["switcher"]["visible"] == false),
    )?;
    require(
        focused(f)?["id"] == *second,
        "Fresh preview Escape changed the committed exact target",
    )?;
    Ok(())
}
