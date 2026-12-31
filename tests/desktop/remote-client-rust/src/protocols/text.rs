use super::*;
pub(super) fn text_clipboard(f: &mut Harness) -> Result<()> {
    let original = f.safe_target()?;
    ensure(
        original["text"] == REMOTE_TEXT,
        "Seeded remote document differs",
    )?;
    let (target, remote_to_local, received_local) = copy_remote(f)?;
    let (reverse_local, local_to_remote, received_remote) = copy_local(f, &target)?;
    ensure(
        original["pid"] == received_remote["pid"],
        "Remote document restarted during text transfer",
    )?;
    let repeated_remote = repeat(f, remote_to_local, local_to_remote, reverse_local)?;
    save(
        &f.out.join("text-clipboard-acceptance.json"),
        &json!({"protocol":f.o.protocol,"scenario":f.o.scenario,"remoteToLocal":remote_to_local,
                "localToRemote":local_to_remote,"remoteText":REMOTE_TEXT,"localText":LOCAL_TEXT,
                "localReceipt":received_local,"remoteReceipt":received_remote,
                "laterRemoteCopyAfterChangedLocalSelection":repeated_remote,"remoteTargetIdentityRetained":true,
                "sourceBytesExactRemoteToLocal":received_local["text"]==REMOTE_TEXT,
                "sourceBytesExactLocalToRemote":received_remote["text"]==LOCAL_TEXT,
                "allowedLineEndingConversion":if f.o.protocol=="rdp" {"local-to-remote LF to CRLF only"}
                else {"none"},"independentDisplays":true,"corpus":["Latin diacritics","Greek","CJK","RTL scripts",
                    "supplementary-plane emoji","combining marks","multiline","tabs","blank lines","trailing newline"],
                "notClaimed":["HTML","files","Windows"]}),
    )?;
    ensure(
        remote_to_local && local_to_remote,
        "Unicode/multiline clipboard differs; exact receipts retained",
    )
}
fn copy_remote(f: &mut Harness) -> Result<(PathBuf, bool, Value)> {
    focus_viewer(f)?;
    chord(f, "a")?;
    chord(f, "c")?;
    pause(1500);
    let target = env::current_exe()?
        .parent()
        .ok_or("Fixture bin")?
        .join("lumen-remote-target");
    let local = f.launch_s(&target, &["--local", "--multiline"], "local-corpus.log")?;
    focus_app(f, "org.lumen.LocalTarget")?;
    let remote_to_local = paste_until(f, true, REMOTE_TEXT)?;
    let received_local = f.target_named("org.lumen.LocalTarget")?;
    f.stop(local)?;
    wait("local document bus release", || {
        Ok(f.target_named("org.lumen.LocalTarget")
            .is_err()
            .then_some(()))
    })?;
    Ok((target, remote_to_local, received_local))
}
fn copy_local(f: &mut Harness, target: &Path) -> Result<(usize, bool, Value)> {
    let seed = f.private.join("local-text.txt");
    fs::write(&seed, LOCAL_TEXT)?;
    let reverse_local = f.launch_s(
        target,
        &["--local", "--multiline", "--seed-file", &s(&seed)],
        "local-corpus-reverse.log",
    )?;
    focus_app(f, "org.lumen.LocalTarget")?;
    wait("seeded local document", || {
        Ok((f.target_named("org.lumen.LocalTarget")?["text"] == LOCAL_TEXT).then_some(()))
    })?;
    chord(f, "a")?;
    chord(f, "c")?;
    pause(1500);
    focus_viewer(f)?;
    let local_to_remote = paste_until(f, false, LOCAL_TEXT)?;
    let received_remote = f.safe_target()?;
    Ok((reverse_local, local_to_remote, received_remote))
}
fn repeat(
    f: &mut Harness,
    remote_to_local: bool,
    local_to_remote: bool,
    reverse_local: usize,
) -> Result<Value> {
    let mut repeated_remote = Value::Null;
    if remote_to_local && local_to_remote && f.o.protocol == "vnc" {
        f.stop(reverse_local)?;
        wait("reverse document bus release", || {
            Ok(f.target_named("org.lumen.LocalTarget")
                .is_err()
                .then_some(()))
        })?;
        focus_viewer(f)?;
        chord(f, "a")?;
        chord(f, "c")?;
        let target = env::current_exe()?
            .parent()
            .ok_or("Fixture bin")?
            .join("lumen-remote-target");
        f.launch_s(
            target,
            &["--local", "--multiline"],
            "local-corpus-repeat.log",
        )?;
        focus_app(f, "org.lumen.LocalTarget")?;
        let passed = paste_until(f, true, LOCAL_TEXT)?;
        repeated_remote = f.target_named("org.lumen.LocalTarget")?;
        ensure(
            passed,
            "Later remote copy was suppressed after changed local selection",
        )?;
    }
    Ok(repeated_remote)
}
