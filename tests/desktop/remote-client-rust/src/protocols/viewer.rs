use super::*;
pub(super) fn interactions(f: &mut Harness) -> Result<()> {
    let original_target = f.safe_target()?;
    let before = focus_app(f, "org.remmina.Remmina")?;
    input(f)?;
    let (full, exited) = fullscreen(f)?;
    let (remote_to_local, received_local) = copy_remote(f)?;
    let (local_to_remote, received_remote) = copy_local(f)?;
    ensure(
        original_target["pid"] == received_remote["pid"],
        "Remote target restarted during viewer interactions",
    )?;
    save(
        &f.out.join("interaction-acceptance.json"),
        &json!({"protocol":f.o.protocol,"actualProvider":"Remmina","actualServer":if f.o.protocol=="vnc" {"WayVNC"}
                else {"xrdp with x11vnc and xrdp-chansrv"},"clipboardDisplaysIndependent":f.o.protocol=="rdp" ||
                    f.remote_display.is_some(),"nativeCompositors":if f.remote_display.is_some() {2}
                else {1},"remoteTargetIdentityRetained":original_target["pid"]==received_remote["pid"],
                "windowsOS":false,"physicalInput":true,"functionKeyF11":true,"fullscreenEntryAndExit":true,
                "fullscreenShortcut":"private configured F12+f host chord","originalViewerID":before["id"],
                "fullscreenViewerID":full["id"],"exitedViewerID":exited["id"],"remoteToLocalClipboard":remote_to_local,
                "localToRemoteClipboard":local_to_remote,"localReceipt":received_local,"remoteReceipt":received_remote,
                "hostClipboardAccess":false,"globalHostKeyClaim":false}),
    )?;
    ensure(
        remote_to_local && local_to_remote,
        "Actual clipboard direction failed; retained interaction diagnostics",
    )
}
fn input(f: &mut Harness) -> Result<()> {
    focus_viewer(f)?;
    pause(400);
    f.capture("interaction-start.png")?;
    save(
        &f.out.join("interaction-semantics.json"),
        &json!(f.semantics()?),
    )?;
    f.keyboard
        .as_mut()
        .ok_or("Keyboard")?
        .type_text("remote-input-receipt")?;
    wait("actual protocol keyboard routing", || {
        Ok((f.target()?["text"] == "remote-input-receipt").then_some(()))
    })?;
    f.keyboard.as_mut().ok_or("Keyboard")?.key(&["-k", "F11"])?;
    wait("actual protocol function key", || {
        Ok(f.target()?["keys"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key["keyval"] == 65480))
            .then_some(()))
    })?;
    Ok(())
}
fn fullscreen(f: &mut Harness) -> Result<(Value, Value)> {
    fullscreen_key(f)?;
    let full = wait("viewer fullscreen entry", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["app_id"] == "org.remmina.Remmina" && node["fullscreen_mode"] == 1))
    })?;
    f.capture("viewer-fullscreen.png")?;
    fullscreen_key(f)?;
    let exited = wait("viewer fullscreen exit", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["app_id"] == "org.remmina.Remmina" && node["fullscreen_mode"] == 0))
    })?;
    Ok((full, exited))
}
fn copy_remote(f: &mut Harness) -> Result<(bool, Value)> {
    focus_viewer(f)?;
    chord(f, "a")?;
    chord(f, "c")?;
    pause(1500);
    let target = env::current_exe()?
        .parent()
        .ok_or("Fixture bin")?
        .join("lumen-remote-target");
    f.launch_s(target, &["--local"], "local-clipboard-target.log")?;
    wait("independent local clipboard target", || {
        Ok(f.target_named("org.lumen.LocalTarget").ok())
    })?;
    focus_app(f, "org.lumen.LocalTarget")?;
    let remote_to_local = paste_until(f, true, "remote-input-receipt")?;
    let received_local = f.target_named("org.lumen.LocalTarget")?;
    Ok((remote_to_local, received_local))
}
fn copy_local(f: &mut Harness) -> Result<(bool, Value)> {
    chord(f, "a")?;
    f.keyboard
        .as_mut()
        .ok_or("Keyboard")?
        .type_text("local-clipboard-receipt")?;
    chord(f, "a")?;
    chord(f, "c")?;
    pause(1500);
    focus_viewer(f)?;
    let local_to_remote = paste_until(f, false, "local-clipboard-receipt")?;
    let received_remote = f.safe_target()?;
    Ok((local_to_remote, received_remote))
}
