use super::*;
pub(super) fn check(
    fixture: &mut Fixture,
    checks: &mut Vec<&'static str>,
    ui_index: usize,
    saved_layout: &Value,
) -> Result<()> {
    let (second_log, old_lease, old_watcher) = start(fixture, ui_index)?;
    pause_watcher(fixture, old_watcher, &second_log, &saved_layout)?;
    resume(fixture, ui_index, old_watcher, &second_log, old_lease)?;
    checks.push("Delayed owned action retains its captured expired lease even after a fresh transport lease arrives");
    checks.push("Stopped transport becomes unavailable while other keyboard controls and layout stay usable; resume \
        never replays its pending action");
    let old_watcher = stop(fixture, ui_index, &second_log)?;
    reconnect(fixture, ui_index, old_watcher, &second_log)?;
    checks.push("Stopped transport with queued action is killed; reconnect drops stale command and fresh action \
        dispatches once");
    Ok(())
}
fn start(fixture: &mut Fixture, ui_index: usize) -> Result<(PathBuf, Value, i32)> {
    let (_second, second_log) = producer_process(fixture, "Watcher restart action", 2)?;
    wait("second row", || {
        Ok((ui(fixture)?["rows"][0]["summary"] == "Watcher restart action").then_some(()))
    })?;
    let old_lease = ui(fixture)?["lease"].clone();
    let old_watcher = wait("owned watcher", || child_watcher(fixture, ui_index))?;
    Ok((second_log, old_lease, old_watcher))
}
fn pause_watcher(
    fixture: &mut Fixture,
    old_watcher: i32,
    second_log: &Path,
    saved_layout: &Value,
) -> Result<()> {
    unsafe {
        libc::kill(old_watcher, libc::SIGSTOP);
    }
    activate(fixture)?;
    pause(200);
    require(
        actions(&second_log)?.is_empty(),
        "Stopped watcher dispatched action",
    )?;
    wait("stopped watcher unavailable", || {
        Ok(unavailable(fixture)?.then_some(()))
    })?;
    probe(fixture, &saved_layout)?;
    unsafe {
        libc::kill(old_watcher, libc::SIGCONT);
    }
    Ok(())
}
fn resume(
    fixture: &mut Fixture,
    ui_index: usize,
    old_watcher: i32,
    second_log: &Path,
    old_lease: Value,
) -> Result<()> {
    wait("new watcher", || {
        Ok(child_watcher(fixture, ui_index)?
            .filter(|pid| *pid != old_watcher)
            .and_then(|_| available(fixture).ok()?.then_some(())))
    })?;
    require(
        actions(&second_log)?.is_empty(),
        "Resumed watcher replayed action",
    )?;
    ipc(
        fixture,
        "activateWithLease",
        &[&old_lease.to_string().trim_matches('"').to_owned()],
    )?;
    pause(200);
    require(
        actions(&second_log)?.is_empty(),
        "Expired lease dispatched action",
    )?;
    Ok(())
}
fn stop(fixture: &mut Fixture, ui_index: usize, second_log: &Path) -> Result<i32> {
    let old_watcher = wait("replacement watcher", || child_watcher(fixture, ui_index))?;
    unsafe {
        libc::kill(old_watcher, libc::SIGSTOP);
    }
    activate(fixture)?;
    pause(200);
    require(
        actions(&second_log)?.is_empty(),
        "Stopped watcher dispatched queued action",
    )?;
    unsafe {
        libc::kill(old_watcher, libc::SIGKILL);
    }
    wait("killed watcher unavailable", || {
        Ok(unavailable(fixture)?.then_some(()))
    })?;
    Ok(old_watcher)
}
fn reconnect(
    fixture: &mut Fixture,
    ui_index: usize,
    old_watcher: i32,
    second_log: &Path,
) -> Result<()> {
    wait("watcher reconnect", || {
        Ok(child_watcher(fixture, ui_index)?
            .filter(|pid| *pid != old_watcher)
            .and_then(|_| {
                let state = ui(fixture).ok()?;
                (state["available"] == true
                    && state["rows"][0]["summary"] == "Watcher restart action")
                    .then_some(())
            }))
    })?;
    activate(fixture)?;
    wait("one fresh action", || {
        Ok((actions(&second_log)?.len() == 1).then_some(()))
    })?;
    pause(250);
    require(
        actions(&second_log)?.len() == 1,
        "Action dispatched more than once",
    )?;
    Ok(())
}
