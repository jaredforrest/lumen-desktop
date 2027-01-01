use super::*;

pub(super) fn verify_undo(
    f: &mut Fixture,
    qml: &Path,
    original: &std::path::Path,
    output: &std::path::Path,
    payload: &[u8; 46],
) -> Result<Value> {
    let after = state(f, qml)?;
    require(
        after["jobs"].as_array().is_some_and(|jobs| jobs.len() == 2),
        "Ctrl+Z started anything other than one Undo",
    )?;
    require(
        after["error"] == ""
            && after["canUndo"] == false
            && !output.exists()
            && fs::read(original)? == payload,
        "Undo changed source, retained destination or advertised consumed record",
    )?;
    Ok(after)
}

pub(super) fn locate(
    f: &mut Fixture,
    payload: &[u8; 46],
    after: &Value,
) -> Result<(Value, PathBuf, PathBuf)> {
    let undo = job(after, "undo").ok_or("Completed Undo receipt")?;
    let recovery = PathBuf::from(
        undo["recoveryPath"]
            .as_str()
            .ok_or("Verified Trash recovery path")?,
    );
    let trash =
        PathBuf::from(f.env.get("XDG_DATA_HOME").ok_or("Private data directory")?).join("Trash");
    require(
        recovery.parent() == Some(trash.join("files").as_path()) && fs::read(&recovery)? == payload,
        "Undo recovery is not the standard Trash payload",
    )?;
    Ok((undo, recovery, trash))
}

pub(super) fn check_record(
    output: &std::path::Path,
    recovery: &std::path::Path,
    trash: &std::path::Path,
) -> Result<(PathBuf, String)> {
    let token = recovery
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Exact Trash token")?;
    let info = trash.join("info").join(format!("{token}.trashinfo"));
    let record = fs::read_to_string(&info)?;
    require(
        record.starts_with("[Trash Info]\nPath=")
            && record.contains(&format!(
                "Path={}\n",
                file_uri(output).trim_start_matches("file://")
            )),
        "Trash record did not retain the exact escaped copied destination",
    )?;
    Ok((info, record))
}

pub(super) fn verify_message(
    f: &mut Fixture,
    after: &Value,
    undo: &Value,
    (recovery, info): (&std::path::Path, &std::path::Path),
    record: &str,
) -> Result<()> {
    require(
        undo["undoMessage"]
            .as_str()
            .is_some_and(|text| text.contains("Put Back")),
        "Undo omitted the existing recovery route",
    )?;
    save(
        &f.options.output.join("undo-complete.json"),
        &json!({"files":after,"trashPayload":recovery,"trashInfo":info,"record":record}),
    )?;
    f.screenshot("undo-complete.png", false)?;
    Ok(())
}

pub(super) fn select(f: &mut Fixture, qml: &Path, recovery: &std::path::Path) -> Result<()> {
    f.ipc(qml, "filesDragTest", "navigate", &["trash:"])?;
    wait_true("real Files listing contains exact Undo Trash token", || {
        let current = state(f, qml)?;
        Ok(current["path"] == "trash:"
            && current["busy"] == false
            && current["rows"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|row| row["path"] == recovery.display().to_string())
            }))
    })?;
    f.ipc(
        qml,
        "filesDragTest",
        "selectPath",
        &[recovery.to_str().ok_or("Trash path")?],
    )?;
    let selected = state(f, qml)?;
    require(
        selected["selected"] == json!([recovery]),
        "Put Back selection did not capture exact Trash token",
    )?;
    save(&f.options.output.join("put-back-selected.json"), &selected)?;
    Ok(())
}

pub(super) fn restore(f: &mut Fixture, qml: &Path, output: &std::path::Path) -> Result<Value> {
    // Same production service call as the existing Put Back menu item;
    // this deliberately makes no claim about physically clicking that menu.
    f.ipc(qml, "filesDragTest", "putBackSelected", &[])?;
    wait_true("existing Put Back service restored copied bytes", || {
        let current = state(f, qml)?;
        Ok(current["working"] == false
            && output.exists()
            && job(&current, "restore")
                .is_some_and(|item| item["state"] == "complete" && item["completed"] == 1))
    })?;
    let restored = state(f, qml)?;
    require(
        restored["jobs"]
            .as_array()
            .is_some_and(|jobs| jobs.len() == 3),
        "Put Back started extra mutations",
    )?;
    Ok(restored)
}

pub(super) fn verify_restored(
    f: &mut Fixture,
    folder: &Path,
    (original, output, payload): (&std::path::Path, &std::path::Path, &[u8; 46]),
    (recovery, info): (&std::path::Path, &std::path::Path),
    (receipt, restored): (&Value, &Value),
) -> Result<()> {
    require(
        fs::read(original)? == payload
            && fs::read(output)? == payload
            && !recovery.exists()
            && !info.exists(),
        "Put Back did not restore exact bytes or left active Trash entry",
    )?;
    require(
        fs::read_to_string(folder.join("drag space # café.txt"))? == "original outbound bytes"
            && fs::read_to_string(folder.join("second.txt"))? == "second outbound bytes",
        "Undo/Put Back changed unrelated Files rows",
    )?;
    save(
        &f.options.output.join("acceptance.json"),
        &json!({
            "passed":true,
            "cases":[
                "native Copy accepted",
                "target-specific Undo label",
                "source/output bytes",
                "physical Ctrl+Z with native Files focus",
                "single Undo job",
                "standard Trash payload and record",
                "exact selected Trash token",
                "existing Put Back service restores bytes",
                "unrelated outputs preserved",
            ],
            "nativeCopy":receipt, "files":restored,"backend":f.options.sway,
            "effects":f.options.effects,"assets":f.assets,
            "scope":concat!(
                "Real Qt native URI offer into actual FilesState/FilesWindow, physical compositor",
                " Ctrl+Z through production key handler, existing Put Back service route. No phys",
                "ical context-menu click or power-loss claim."
            )
        }),
    )?;
    f.screenshot("put-back-complete.png", false)?;
    Ok(())
}
