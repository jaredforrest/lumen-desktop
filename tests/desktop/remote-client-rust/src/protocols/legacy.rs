const LEGACY: &str = "legacy café £\ncompatible\ttext\n";
use super::*;
pub(super) fn legacy_clipboard(f: &mut Harness) -> Result<()> {
    let legacy_server = start(f)?;
    let (viewer, original, target, seed) = documents(f)?;
    let (before_reject, wire_received) = compatible(f, &target, &seed)?;
    let unsupported_local = unsupported(f, &target, &seed)?;
    let warning = warning(f)?;
    let dialog = modal(f, &viewer)?;
    let unchanged = unchanged(f, &before_reject, &original)?;
    close(f, &dialog)?;
    let (rejected_paste_preserved, input_receipt) = resume_input(f)?;
    let changed_receipt = changed(f, unsupported_local)?;
    let disconnect_dialog = warning_before_loss(f, &target, &seed)?;
    disconnect(f, &disconnect_dialog, &viewer, legacy_server)?;
    let after_disconnect = after_loss(f, &original, &changed_receipt)?;
    save(
        &f.out.join("legacy-clipboard-acceptance.json"),
        &json!({
        "protocol":"VNC", "actualServer":
            "x11vnc with X11 TARGETS property type repair; legacy RFB capabilities unchanged",
            "transport":"unencrypted RFB inside disposable loopback namespace only",
        "independentDisplays":true, "representableLatin1Source":LEGACY, "representableReceipt":before_reject,
        "actualServerReceivedLatin1Hex":"6c656761637920636166e920a30a636f6d70617469626c6509746578740a",
        "actualServerReceivedLatin1Bytes":wire_received,
        "unrepresentableSource":LOCAL_TEXT, "rejection":warning, "unchangedReceipt":unchanged,
        "originatingViewer":viewer, "ownedModalDialog":dialog,
        "connectionInputReceipt":input_receipt, "changedCompatibleClipboardReceipt":changed_receipt,
            "remoteTargetIdentityRetained":true,
        "warningBeforeActualServerLoss":disconnect_dialog, "warningRemovedOnDisconnect":true,
        "disconnectTrigger":if f.o.scenario == "legacy-clipboard-close" {"explicit captured window close"}
        else {"actual server loss"},
        "warningAcknowledgedBeforeExplicitClose":f.o.scenario == "legacy-clipboard-close",
        "generationInvalidationCount":f.log("remmina.log").matches("VNC clipboard generation invalidated:").count(),
        "afterDisconnectTarget":after_disconnect,
        "rejectedPastePreservedPriorClipboard":rejected_paste_preserved,
        "notClaimed":["encrypted legacy connection", "HTML", "files", "Windows"]}),
    )
}
fn start(f: &mut Harness) -> Result<usize> {
    let password_file = f.private.join("legacy-vnc-password");
    f.quiet(
        f.o.tool("x11vnc").join("bin/x11vnc"),
        &["-storepasswd", &f.password, &s(&password_file)],
    )?;
    // The disposable Xvfb has no login/display manager whose windows need protection.
    f.env.insert("X11VNC_AVOID_WINDOWS".into(), "never".into());
    let legacy_server = f.launch_s(
        f.o.tool("x11vnc").join("bin/x11vnc"),
        &[
            "-display",
            "127.0.0.1:55",
            "-rfbport",
            "5906",
            "-listen",
            "127.0.0.1",
            "-rfbauth",
            &s(&password_file),
            "-forever",
            "-shared",
            "-noxdamage",
            "-noshm",
            "-debug_sel",
        ],
        "legacy-x11vnc.log",
    )?;
    f.env.remove("X11VNC_AVOID_WINDOWS");
    wait("private legacy VNC server", || {
        Ok(
            TcpStream::connect_timeout(&"127.0.0.1:5906".parse()?, Duration::from_millis(100))
                .ok()
                .map(|_| ()),
        )
    })?;
    fs::write(
        &f.profile,
        "[remmina]\nname=Disposable legacy clipboard\nprotocol=VNC\nserver=127.0.0.1:5906\ncolordepth=32\nquality=9\nscale=1\nviewmode=1\ndisableclipboard=0\ndisablepasswordstoring=1\n",
    )?;
    f.connect()?;
    let password = f.password.clone();
    f.password(&password)?;
    wait("actual authenticated legacy viewer", || {
        Ok(f.log("remmina.log")
            .contains("Connect signal emitted")
            .then_some(()))
    })?;
    wait("actual legacy X11 selection owner readiness", || {
        Ok(f.log("legacy-x11vnc.log")
            .contains("created selwin:")
            .then_some(()))
    })?;
    Ok(legacy_server)
}
mod sources;
use sources::*;
fn unsupported(f: &mut Harness, target: &Path, seed: &Path) -> Result<usize> {
    fs::write(&seed, LOCAL_TEXT)?;
    let unsupported_local = f.launch_s(
        &target,
        &["--local", "--multiline", "--seed-file", &s(&seed)],
        "legacy-unsupported-local.log",
    )?;
    focus_app(f, "org.lumen.LocalTarget")?;
    wait("unsupported local source ready", || {
        Ok((f.target_named("org.lumen.LocalTarget")?["text"] == LOCAL_TEXT).then_some(()))
    })?;
    chord(f, "a")?;
    pause(1500);
    chord(f, "c")?;
    // Wayland grants the clipboard selection to the focused receiving client.
    focus_viewer(f)?;
    Ok(unsupported_local)
}
mod warnings;
use warnings::*;
fn resume_input(f: &mut Harness) -> Result<(bool, Value)> {
    focus_viewer(f)?;
    let rejected_paste_preserved = paste_until(f, false, LEGACY)?;
    ensure(
        rejected_paste_preserved,
        "Rejected Unicode text replaced the legacy server clipboard",
    )?;
    chord(f, "a")?;
    f.keyboard
        .as_mut()
        .ok_or("Keyboard")?
        .type_text("still-connected")?;
    wait("legacy connection input after clipboard rejection", || {
        Ok((f.safe_target()?["text"] == "still-connected").then_some(()))
    })?;
    let input_receipt = f.safe_target()?;
    Ok((rejected_paste_preserved, input_receipt))
}
fn changed(f: &mut Harness, unsupported_local: usize) -> Result<Value> {
    focus_app(f, "org.lumen.LocalTarget")?;
    chord(f, "a")?;
    f.keyboard
        .as_mut()
        .ok_or("Keyboard")?
        .type_text("new-compatible-selection")?;
    chord(f, "a")?;
    chord(f, "c")?;
    focus_viewer(f)?;
    ensure(
        paste_until(f, false, "new-compatible-selection")?,
        "Changed compatible clipboard remained blocked after a rejection",
    )?;
    let changed_receipt = f.safe_target()?;
    f.stop(unsupported_local)?;
    wait("changed document bus release", || {
        Ok(f.target_named("org.lumen.LocalTarget")
            .is_err()
            .then_some(()))
    })?;
    Ok(changed_receipt)
}
mod disconnect;
use disconnect::*;
fn documents(f: &mut Harness) -> Result<(Value, Value, PathBuf, PathBuf)> {
    let viewer = focus_app(f, "org.remmina.Remmina")?;
    let original = f.safe_target()?;
    let target = env::current_exe()?
        .parent()
        .ok_or("Fixture bin")?
        .join("lumen-remote-target");
    let seed = f.private.join("legacy-source.txt");
    fs::write(&seed, LEGACY)?;
    Ok((viewer, original, target, seed))
}
fn unchanged(f: &mut Harness, before_reject: &Value, original: &Value) -> Result<Value> {
    let unchanged = f.safe_target()?;
    ensure(
        unchanged["text"] == before_reject["text"] && unchanged["pid"] == original["pid"],
        "Unsupported clipboard changed the remote document",
    )?;
    Ok(unchanged)
}
