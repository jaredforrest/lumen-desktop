use super::*;

pub(super) fn unreadable(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    // Descriptor-level broken-file cases must return without waiting for a FIFO
    // peer or allocating the complete oversized declaration.
    for name in ["shortcut-editor.json", "shortcuts.json"] {
        for fifo in [true, false] {
            let path = editor.config.join(name);
            fs::remove_file(&path)?;
            if fifo {
                use std::os::unix::ffi::OsStrExt;
                let c = std::ffi::CString::new(path.as_os_str().as_bytes())?;
                require(
                    unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0,
                    "FIFO setup",
                )?;
            } else {
                fs::write(&path, vec![b' '; 700 * 1024])?;
            }
            let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
            require(
                response["available"] == false && response["editable"] == false,
                "Broken declaration accepted",
            )?;
            evidence.push(json!({"case":format!("{name} {}", if fifo {"FIFO"} else {"oversize"}),"response":response}));
            publish(&editor.initial["bundle"], editor.config)?;
        }
    }
    Ok(())
}

pub(super) fn declarative(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
) -> Result<()> {
    for (field, name) in [
        ("editor", "shortcut-editor.json"),
        ("registry", "shortcuts.json"),
    ] {
        let path = editor.config.join(name);
        fs::remove_file(&path)?;
        symlink(
            default_bundle[field]
                .as_str()
                .ok_or("Immutable declaration")?,
            &path,
        )?;
    }
    let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        response["runtimeConfirmed"] == true && response["editable"] == true,
        "Declarative store symlink was rejected",
    )?;
    evidence.push(json!({"case":"declarative immutable symlink targets","response":response}));
    publish(&editor.initial["bundle"], editor.config)?;
    Ok(())
}

pub(super) fn witness(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    record: &std::path::Path,
) -> Result<()> {
    let backup = record.with_extension("safe");
    fs::rename(record, &backup)?;
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(record.as_os_str().as_bytes())?;
    require(
        unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0,
        "Witness FIFO setup",
    )?;
    let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        response["runtimeConfirmed"] == false && response["editable"] == false,
        "FIFO witness accepted",
    )?;
    evidence.push(json!({"case":"FIFO witness","response":response}));
    fs::remove_file(record)?;
    fs::rename(backup, record)?;
    Ok(())
}

pub(super) fn contention(editor: &Editor, evidence: &mut Vec<Value>) -> Result<(PathBuf, PathBuf)> {
    let transaction = editor.root.join("runtime/lumen-shortcut-settings");
    let lock = transaction.join("transaction.lock");
    use std::os::fd::AsRawFd;
    let held = fs::OpenOptions::new().read(true).write(true).open(&lock)?;
    require(
        unsafe { libc::flock(held.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
        "Fixture lock contention setup",
    )?;
    let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        response["exitSuccess"] == false
            && response["editable"] == false
            && response["error"]
                .as_str()
                .is_some_and(|s| s.contains("in progress")),
        "Contended status did not fail promptly",
    )?;
    evidence.push(json!({"case":"nonblocking transaction contention","response":response}));
    drop(held);
    Ok((transaction, lock))
}

pub(super) fn permissions(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    transaction: &std::path::Path,
    lock: &std::path::Path,
) -> Result<()> {
    for directory in [false, true] {
        let path = if directory { transaction } else { lock };
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(if directory { 0o777 } else { 0o666 }),
        )?;
        let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        require(
            response["exitSuccess"] == false && response["editable"] == false,
            "Unsafe transaction metadata accepted",
        )?;
        evidence.push(json!({"case":if directory {"unsafe transaction directory"}
                    else {"unsafe transaction lock"},"response":response}));
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(if directory { 0o700 } else { 0o600 }),
        )?;
    }
    Ok(())
}

pub(super) fn links(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    transaction: &std::path::Path,
    lock: &std::path::Path,
) -> Result<()> {
    for directory in [false, true] {
        let path = if directory { transaction } else { lock };
        let original = path.with_extension("original");
        fs::rename(path, &original)?;
        symlink(&original, path)?;
        let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        require(
            response["exitSuccess"] == false && response["editable"] == false,
            "Linked transaction path accepted",
        )?;
        evidence.push(json!({"case":if directory {"linked transaction directory"}
                    else {"linked transaction lock"},"response":response}));
        fs::remove_file(path)?;
        fs::rename(original, path)?;
    }
    Ok(())
}
