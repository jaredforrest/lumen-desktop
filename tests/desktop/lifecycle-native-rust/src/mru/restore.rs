use super::*;

pub(super) fn cancel_preview(f: &mut Fixture, expected: [&'static str; 3]) -> Result<()> {
    let preview = selected(f, IDS[1])?;
    require(
        ordered(&json!({"items":preview["items"]}), "items") == expected,
        "Switcher relative order differs before restart",
    )?;
    order(f, &expected)?;
    physical(f, "Escape")?;
    wait_true("physical Escape closes preview", || {
        Ok(state(f)?["switcher"]["visible"] == false)
    })?;
    order(f, &expected)?;
    Ok(())
}

pub(super) fn restart_observer(
    f: &mut Fixture,
    expected: [&'static str; 3],
    retained: &Value,
) -> Result<()> {
    f.ipc("mruAudit", "restartObserver", &[])?;
    wait_true("observer restart outage", || {
        Ok(state(f)?["available"] == false)
    })?;
    wait_true("observer validates retained instance", || {
        Ok(state(f)?["available"] == true
            && zero(f)?
            && instances(&state(f)?, IDS[1])? == *retained)
    })?;
    order(f, &expected)?;
    save(
        &f.options.output.join("mru-observer-recovered.json"),
        &state(f)?,
    )?;
    Ok(())
}

pub(super) fn restart_desktop(
    f: &mut Fixture,
    desktop: usize,
    children: &[usize],
    qml: &std::path::Path,
) -> Result<()> {
    f.stop(desktop)?;
    for child in children {
        require(
            f.processes[*child].alive()?,
            "Shell restart terminated external client",
        )?;
    }
    f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path")?],
        "desktop-restarted.log",
    )?;
    Ok(())
}

pub(super) fn verify_history(
    f: &mut Fixture,
    expected: [&'static str; 3],
    retained: &Value,
    initial: &Value,
) -> Result<()> {
    wait_true("new shell validates same zero-window identity", || {
        Ok(state(f)?["available"] == true
            && zero(f)?
            && instances(&state(f)?, IDS[1])? == *retained)
    })?;
    order(f, &expected)?;
    let recovered = state(f)?;
    require(
        recovered["sessionEpoch"] == initial["sessionEpoch"],
        "Shell restart changed compositor epoch",
    )?;
    save(
        &f.options.output.join("mru-shell-recovered.json"),
        &recovered,
    )?;
    require(
        ordered(&recovered, "observerHistory") == expected,
        "Observer journal order differs from recovered shell",
    )?;
    Ok(())
}

pub(super) fn reopen(f: &mut Fixture, expected: [&'static str; 3]) -> Result<u64> {
    let preview = selected(f, IDS[1])?;
    let commits = preview["commits"].as_u64().ok_or("Switcher commit count")?;
    order(f, &expected)?;
    physical(f, "Return")?;
    wait_true("physical commit reopens retained owner", || {
        Ok(client(f, 1)?["windows"] == 2 && state(f)?["active"] == IDS[1])
    })?;
    Ok(commits)
}

pub(super) fn commit(
    f: &mut Fixture,
    retained: &Value,
    children: &[usize],
    commits: u64,
) -> Result<()> {
    require(
        instances(&state(f)?, IDS[1])? == *retained && f.processes[children[1]].alive()?,
        "Switcher replaced retained process",
    )?;
    wait_true("physical commit recorded exactly once", || {
        Ok(state(f)?["switcher"]["commits"] == commits + 1)
    })?;
    order(f, &[IDS[1], IDS[2], IDS[0]])?;
    Ok(())
}
