use super::*;
pub(super) fn check(fixture: &mut Fixture) -> Result<(String, Value)> {
    let (icon_url, old_frame) = initial(fixture)?;
    start_ui(fixture)?;
    let helper = fixture
        .vars
        .get("LUMEN_NOTIFICATION_HELPER")
        .ok_or("Missing helper")?
        .clone();
    let _watcher = fixture.start("transport.log", &helper, &["watch"], true)?;
    let (held, transport, locked_position) = begin(fixture)?;
    inject(fixture, &old_frame, &icon_url)?;
    check_frames(fixture, &transport, locked_position)?;
    history(fixture)?;
    unlock(fixture, held)?;
    wait("unlocked UI", || {
        Ok(ui(fixture)?["accessible"]
            .as_str()
            .is_some_and(|s| s.contains("Private subject two"))
            .then_some(()))
    })?;
    Ok((helper, old_frame))
}
fn initial(fixture: &mut Fixture) -> Result<(String, Value)> {
    let icon = fixture.private.join("Private-icon.png");
    fs::copy(fixture.assets.join("shell/wallpaper.png"), &icon)?;
    let icon_url = format!("file://{}", icon.display());
    let _first = fixture.notify("one", &icon_url, true)?;
    let old_frame = fixture.snapshot()?;
    require(
        old_frame.to_string().contains("Private body one"),
        "Initial body absent",
    )?;
    Ok((icon_url, old_frame))
}
fn start_ui(fixture: &mut Fixture) -> Result<()> {
    let palette = read(&fixture.assets.join("appearance/palette.json"))?;
    let appearance = fixture
        .private
        .join("XDG_STATE_HOME/lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Invalid appearance path")?)?;
    save(
        &appearance,
        &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
    )?;
    fixture
        .vars
        .insert("LUMEN_APPEARANCE_STATE".into(), path(&appearance));
    let qml = path(&fixture.qml);
    let _ui = fixture.start("ui.log", "quickshell", &["-p", &qml], false)?;
    wait("notification UI", || {
        let value = ui(fixture)?;
        Ok((value["available"] == true
            && value["accessible"]
                .as_str()
                .is_some_and(|s| s.contains("Private subject one")))
        .then_some(()))
    })?;
    Ok(())
}
fn begin(fixture: &mut Fixture) -> Result<(usize, PathBuf, usize)> {
    let held = lock(fixture)?;
    redacted(fixture)?;
    let transport = fixture.options.output.join("transport.log");
    wait("redacted lock transport", || {
        let rows = frames(&transport)?;
        if rows.is_empty() {
            return Ok(None);
        };
        Ok((state_frame(fixture, &rows)?["lock"]["locked"] == true).then_some(()))
    })?;
    let locked_position = frames(&transport)?
        .iter()
        .position(|row| row["lock"] == json!({"known":true,"locked":true}))
        .ok_or("Missing locked frame")?;
    Ok((held, transport, locked_position))
}
fn inject(fixture: &mut Fixture, old_frame: &Value, icon_url: &str) -> Result<()> {
    wait("redacted UI", || {
        Ok((!sensitive(&ui(fixture)?)).then_some(()))
    })?;
    fixture.ipc("notificationAudit", "inject", &[&old_frame.to_string()])?;
    require(!sensitive(&ui(fixture)?), "Stale frame disclosed content")?;
    fixture.notify("two", &icon_url, true)?;
    redacted(fixture)?;
    wait("two redacted UI rows", || {
        Ok((ui(fixture)?["rows"]
            .as_array()
            .is_some_and(|v| v.len() == 2))
        .then_some(()))
    })?;
    require(!sensitive(&ui(fixture)?), "Locked UI disclosed body")?;
    Ok(())
}
fn check_frames(fixture: &mut Fixture, transport: &Path, locked_position: usize) -> Result<()> {
    wait("two transport rows", || {
        let rows = frames(&transport)?;
        if rows.is_empty() {
            return Ok(None);
        };
        Ok(state_frame(fixture, &rows)?["rows"]
            .as_array()
            .is_some_and(|v| v.len() == 2)
            .then_some(()))
    })?;
    require(
        frames(&transport)?[locked_position..]
            .iter()
            .all(|v| !sensitive(v)),
        "Locked transport leaked content",
    )?;
    Ok(())
}
fn history(fixture: &mut Fixture) -> Result<()> {
    let retained = fixture.private.join("history/history.json");
    let text = fs::read_to_string(&retained)?;
    require(
        text.contains("Private body one") && text.contains("Private body two"),
        "Retained history lost original content",
    )?;
    require(
        fs::metadata(&retained)?.permissions().mode() & 0o777 == 0o600
            && fs::metadata(retained.parent().ok_or("History parent")?)?
                .permissions()
                .mode()
                & 0o777
                == 0o700,
        "History permissions changed",
    )?;
    Ok(())
}
