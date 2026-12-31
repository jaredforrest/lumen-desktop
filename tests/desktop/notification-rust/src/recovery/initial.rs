use super::*;
pub(super) fn logs(fixture: &Fixture) -> Result<()> {
    for name in ["ui.log", "ui-restart.log"] {
        let log = fs::read_to_string(fixture.options.output.join(name))?;
        require(
            ![
                "TypeError:",
                "ReferenceError:",
                "Binding loop",
                "Failed to load configuration",
                "Cannot assign",
                "PyGIDeprecationWarning",
                "ResourceWarning",
            ]
            .iter()
            .any(|marker| log.contains(marker)),
            format!("UI log failure in {name}: {log}"),
        )?;
    }
    Ok(())
}
pub(super) fn prepare(fixture: &mut Fixture) -> Result<()> {
    let state_qml = fixture.private.join("assets/shell/NotificationState.qml");
    fs::set_permissions(&state_qml, fs::Permissions::from_mode(0o600))?;
    let text = fs::read_to_string(&state_qml)?;
    require(
        text.contains("stdout:SplitParser {onRead:line=>root.applyState(line)}"),
        "Notification watcher source changed",
    )?;
    fs::write(&state_qml,text.replace("stdout:SplitParser {onRead:line=>root.applyState(line)}","stdout:SplitParser \
        {onRead:line=>root.applyState(line)}\n        stderr:SplitParser \
        {onRead:line=>console.log(\"WATCHER_STDERR:\"+line)}"))?;
    fixture.start("keyboard.log", "wtype", &["-s", "60000"], false)?;
    Ok(())
}
pub(super) fn initial(fixture: &mut Fixture) -> Result<(usize, PathBuf, usize)> {
    let (first, first_log) = producer_process(fixture, "Before producer death", 1)?;
    let ui_index = start_ui(fixture, "ui.log")?;
    wait("first actionable row", || {
        let state = ui(fixture)?;
        Ok((state["available"] == true
            && state["rows"][0]["actions"]
                .as_array()
                .is_some_and(|a| !a.is_empty()))
        .then_some(()))
    })?;
    Ok((first, first_log, ui_index))
}
pub(super) fn layout(fixture: &mut Fixture) -> Result<Value> {
    ipc(fixture, "configure", &[])?;
    let saved_layout = ui(fixture)?["layout"].clone();
    let layout_file = PathBuf::from(
        fixture
            .vars
            .get("XDG_STATE_HOME")
            .ok_or("Missing state root")?,
    )
    .join("lumen-desktop/session/notification-centre.json");
    wait("saved widget layout", || {
        Ok(
            (layout_file.exists() && read(&layout_file).ok().as_ref() == Some(&saved_layout))
                .then_some(()),
        )
    })?;
    Ok(saved_layout)
}
pub(super) fn revoke(fixture: &mut Fixture, first: usize, first_log: &Path) -> Result<()> {
    crash(fixture, first)?;
    wait("revoked producer action", || {
        Ok(ui(fixture)?["rows"][0]["actions"]
            .as_array()
            .is_some_and(Vec::is_empty)
            .then_some(()))
    })?;
    activate(fixture)?;
    pause(200);
    require(
        actions(&first_log)?.is_empty(),
        "Dead producer received action",
    )?;
    Ok(())
}
