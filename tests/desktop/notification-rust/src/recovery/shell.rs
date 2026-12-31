use super::*;
pub(super) fn check(
    fixture: &mut Fixture,
    checks: &mut Vec<&'static str>,
    ui_index: usize,
    saved_layout: &Value,
) -> Result<()> {
    let (fourth_log, retained, history_before) = restart(fixture, ui_index)?;
    wait("restored shell", || {
        Ok(
            (available(fixture)? && ui(fixture)?["rows"][0]["summary"] == "Shell restart action")
                .then_some(()),
        )
    })?;
    require(
        fs::read(&retained)? == history_before && ui(fixture)?["layout"] == *saved_layout,
        "Shell restart changed persisted state",
    )?;
    probe(fixture, &saved_layout)?;
    action(fixture, &fourth_log)?;
    checks.push("Owned shell SIGKILL preserves widget layout, service history and producer identity; fresh keyboard \
        control and action each dispatch once");
    Ok(())
}
fn restart(fixture: &mut Fixture, ui_index: usize) -> Result<(PathBuf, PathBuf, Vec<u8>)> {
    let (_fourth, fourth_log) = producer_process(fixture, "Shell restart action", 4)?;
    wait("fourth row", || {
        Ok((ui(fixture)?["rows"][0]["summary"] == "Shell restart action").then_some(()))
    })?;
    let retained = fixture.private.join("history/history.json");
    let history_before = fs::read(&retained)?;
    let old_watcher = wait("shell watcher", || child_watcher(fixture, ui_index))?;
    crash(fixture, ui_index)?;
    wait("shell watcher gone", || {
        Ok(watcher_gone(old_watcher).then_some(()))
    })?;
    start_ui(fixture, "ui-restart.log")?;
    Ok((fourth_log, retained, history_before))
}
fn action(fixture: &mut Fixture, fourth_log: &Path) -> Result<()> {
    activate(fixture)?;
    wait("fresh shell action", || {
        Ok((actions(&fourth_log)?.len() == 1).then_some(()))
    })?;
    pause(250);
    require(
        actions(&fourth_log)?.len() == 1,
        "Shell action dispatched more than once",
    )?;
    Ok(())
}
