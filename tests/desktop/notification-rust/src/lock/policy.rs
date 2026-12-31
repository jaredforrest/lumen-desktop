use super::*;
pub(super) fn check(fixture: &mut Fixture, helper: &str) -> Result<()> {
    let auth_text = auth(fixture)?;
    production(fixture, &auth_text)?;
    fallback(fixture)?;
    never(fixture)?;
    let held = always(fixture)?;
    allowed(fixture, &helper)?;
    fixture
        .vars
        .insert("LUMEN_LOCK_PREVIEWS".into(), "0".into());
    fixture.server = fixture.start("notifications-host-denied.log", &helper, &["serve"], false)?;
    wait("host denied", || {
        Ok((fixture.snapshot()?["lock"]["locked"] == true).then_some(()))
    })?;
    redacted(fixture)?;
    unlock(fixture, held)?;
    Ok(())
}
fn auth(fixture: &mut Fixture) -> Result<String> {
    let auth = fixture.private.join("assets/auth");
    fs::set_permissions(&auth, fs::Permissions::from_mode(0o700))?;
    let auth_qml = auth.join("lock.qml");
    fs::set_permissions(&auth_qml, fs::Permissions::from_mode(0o600))?;
    symlink(
        fixture.private.join("assets/shell/wallpaper.png"),
        auth.join("wallpaper.png"),
    )?;
    let text = fs::read_to_string(&auth_qml)?;
    let position = text
        .rfind('}')
        .ok_or("Production lock QML missing root end")?;
    fs::write(
        &auth_qml,
        format!(
            "{}\n IpcHandler {{target:\"lockFixture\";function \
                unlock():void{{sessionLock.locked=false;Qt.quit();}}}}\n}}{}",
            &text[..position],
            &text[position + 1..]
        ),
    )?;
    let auth_text = path(&auth_qml);
    Ok(auth_text)
}
fn production(fixture: &mut Fixture, auth_text: &str) -> Result<()> {
    let locker = fixture.start(
        "production-lock.log",
        "quickshell",
        &["-p", &auth_text],
        false,
    )?;
    wait("production lock", || {
        Ok((fixture.snapshot()?["lock"]["locked"] == true).then_some(()))
    })?;
    redacted(fixture)?;
    call(
        "quickshell",
        &["-p", &auth_text, "ipc", "call", "lockFixture", "unlock"],
        &fixture.vars,
    )?;
    require(
        fixture.children.0[locker].wait()?.success(),
        "Production lock failed",
    )?;
    wait("production unlock", || {
        Ok((fixture.snapshot()?["lock"]["locked"] == false).then_some(()))
    })?;
    Ok(())
}
fn fallback(fixture: &mut Fixture) -> Result<()> {
    let fallback = fixture.start("fallback-lock.log", "swaylock", &["-c", "080b0f"], false)?;
    wait("fallback lock", || {
        Ok((fixture.snapshot()?["lock"]["locked"] == true).then_some(()))
    })?;
    redacted(fixture)?;
    fixture.children.signal(fallback, libc::SIGKILL);
    fixture.children.0[fallback].wait()?;
    require(
        fixture.snapshot()?["lock"]["locked"] == true,
        "Fallback client death unlocked",
    )?;
    redacted(fixture)?;
    let replacement = lock(fixture)?;
    unlock(fixture, replacement)?;
    Ok(())
}
fn never(fixture: &mut Fixture) -> Result<()> {
    fixture.preference("never")?;
    wait("never preference", || {
        Ok((fixture.snapshot()?["preview"] == "never").then_some(()))
    })?;
    redacted(fixture)?;
    wait("never UI", || Ok((!sensitive(&ui(fixture)?)).then_some(())))?;
    call(
        "grim",
        &[&path(
            &fixture.options.output.join("redacted-notification.png"),
        )],
        &fixture.vars,
    )?;
    Ok(())
}
fn always(fixture: &mut Fixture) -> Result<usize> {
    fixture.preference("always")?;
    wait("always preference", || {
        Ok((fixture.snapshot()?["previewsVisible"] == true).then_some(()))
    })?;
    let held = lock(fixture)?;
    redacted(fixture)?;
    fixture.children.stop(fixture.server)?;
    wait("server shutdown UI", || {
        Ok((ui(fixture)?["available"] == false).then_some(()))
    })?;
    Ok(held)
}
fn allowed(fixture: &mut Fixture, helper: &str) -> Result<()> {
    fixture
        .vars
        .insert("LUMEN_LOCK_PREVIEWS".into(), "1".into());
    fixture.server = fixture.start("notifications-host-allowed.log", &helper, &["serve"], false)?;
    wait("host allowed", || {
        let value = fixture.snapshot()?;
        Ok((value["previewsVisible"] == true && value["lock"]["locked"] == true).then_some(()))
    })?;
    require(
        fixture.snapshot()?.to_string().contains("Private body"),
        "Host override not visible",
    )?;
    fixture.children.stop(fixture.server)?;
    wait("host allowed shutdown", || {
        Ok((ui(fixture)?["available"] == false).then_some(()))
    })?;
    Ok(())
}
