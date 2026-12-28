use super::*;

pub(super) fn hide_target(f: &mut Fixture, initial: &Value) -> Result<Value> {
    focus(f, IDS[0])?;
    order(f, &[IDS[0], IDS[1], IDS[2]])?;
    // Capture a zero-window owner, remove that exact process, then release a real
    // decision key. A dead captured owner must never launch a replacement instance.
    focus(f, IDS[0])?;
    fs::write(
        f.options.output.join("client-2/command"),
        "hide all windows",
    )?;
    wait_true("stale target windows hidden", || {
        Ok(client(f, 2)?["windows"] == 0)
    })?;
    let original_instances = instances(initial, IDS[2])?;
    Ok(original_instances)
}

pub(super) fn wait_for_owner(
    f: &mut Fixture,
    original_instances: &Value,
    children: &[usize],
) -> Result<()> {
    wait_true(
        "same retained owner published after its last native surface closes",
        || {
            let observed = state(f)?;
            save(
                &f.options.output.join("mru-stale-target-readiness.json"),
                &observed,
            )?;
            Ok(observed["apps"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["appId"] == IDS[2] && row["zeroWindows"] == true && row["windowCount"] == 0
                })
            }) && observed["windows"]
                .as_array()
                .is_some_and(|windows| !windows.iter().any(|window| window == IDS[2]))
                && instances(&observed, IDS[2])? == *original_instances
                && f.processes[children[2]].alive()?)
        },
    )?;
    Ok(())
}

pub(super) fn remove_owner(f: &mut Fixture, children: &[usize]) -> Result<Value> {
    let captured = selected(f, IDS[2])?;
    let commits = captured["commits"].clone();
    f.stop(children[2])?;
    wait_true("captured process removed from observer", || {
        Ok(state(f)?["apps"]
            .as_array()
            .is_some_and(|rows| !rows.iter().any(|row| row["appId"] == IDS[2])))
    })?;
    Ok(commits)
}

pub(super) fn reject_commit(f: &mut Fixture, children: &[usize], commits: &Value) -> Result<()> {
    physical(f, "Return")?;
    wait_true("stale physical commit fails closed", || {
        let v = state(f)?;
        Ok(v["switcher"]["visible"] == false
            && v["switcher"]["phase"] == "cancelled"
            && v["switcher"]["commits"] == *commits)
    })?;
    require(
        !f.processes[children[2]].alive()? && state(f)?["active"] == IDS[0],
        "Stale owner changed active application",
    )?;
    save(&f.options.output.join("mru-final.json"), &state(f)?)?;
    Ok(())
}

pub(super) fn check_shutdown(f: &mut Fixture) -> Result<()> {
    // Reap first: errors emitted during shutdown are part of the acceptance result.
    for child in f.processes.iter_mut().rev() {
        child.stop()?;
    }
    for log in ["desktop.log", "desktop-restarted.log"] {
        let text = fs::read_to_string(f.options.output.join(log))?;
        for marker in [
            "TypeError:",
            "ReferenceError:",
            "Failed to load configuration",
        ] {
            require(!text.contains(marker), format!("Shell emitted {marker}"))?;
        }
    }
    Ok(())
}
