use super::*;

pub(super) fn prepare(f: &mut Fixture, folder: &Path) -> Result<PathBuf> {
    // The namespace's /tmp and retained /artifacts may be distinct mounts.
    // Mirror ordinary same-volume home/Trash placement for this supported Undo
    // journey; cross-volume refusal is independently covered by endpoint tests.
    let destination = f.options.output.join("CopyUndoFiles");
    fs::create_dir(&destination)?;
    for name in ["drag space # café.txt", "second.txt"] {
        fs::copy(folder.join(name), destination.join(name))?;
    }
    Ok(destination)
}

pub(super) fn open_destination(f: &mut Fixture, qml: &Path, folder: &Path) -> Result<()> {
    f.ipc(
        qml,
        "filesDragTest",
        "navigate",
        &[folder.to_str().ok_or("Copy Undo destination")?],
    )?;
    wait_true("same-volume owned Files destination listing", || {
        let current = state(f, qml)?;
        Ok(current["path"] == folder.display().to_string()
            && current["busy"] == false
            && current["rows"]
                .as_array()
                .is_some_and(|rows| rows.len() == 2))
    })?;
    Ok(())
}

pub(super) fn send(
    f: &mut Fixture,
    (qml, peer): (&Path, &Path),
    original: &std::path::Path,
    output: &std::path::Path,
    payload: &[u8; 46],
) -> Result<Value> {
    let receipt = offer(
        f,
        (qml, peer),
        "copy-undo",
        crate::files_drag::Transfer {
            payload: &file_uri(original),
            mime: "text/uri-list",
            action: 1,
        },
        crate::files_drag::DropPlan::default(),
    )?;
    wait_true("native Copy completed with exact named Undo", || {
        let current = state(f, qml)?;
        Ok(job(&current, "copy").is_some_and(|item| {
            item["state"] == "complete"
                && item["completed"] == 1
                && item["selected"] == output.display().to_string()
        }) && current["working"] == false
            && current["canUndo"] == true
            && current["undoKind"] == "copy"
            && current["undoLabel"] == "Undo Copy of “copy undo # café.txt”")
    })?;
    require(
        fs::read(original)? == payload && fs::read(output)? == payload,
        "Native Copy source/output bytes differ",
    )?;
    Ok(receipt)
}

pub(super) fn verify_copy(f: &mut Fixture, qml: &Path) -> Result<Value> {
    let before = state(f, qml)?;
    require(
        before["jobs"]
            .as_array()
            .is_some_and(|jobs| jobs.len() == 1),
        "Copy started unexpected extra jobs",
    )?;
    save(&f.options.output.join("copy-complete.json"), &before)?;
    f.screenshot("copy-complete.png", false)?;
    Ok(before)
}

pub(super) fn focus(
    f: &mut Fixture,
    qml: &Path,
    output: &std::path::Path,
    before: &Value,
) -> Result<()> {
    // Establish actual pointer focus on the copied row. The deliberately small
    // shell stub cannot supply the full shell's window-activation fallback.
    let at = before["points"]
        .as_array()
        .ok_or("Owned row points")?
        .iter()
        .find(|row| row["path"] == output.display().to_string())
        .ok_or("Exact copied row")?["at"]
        .clone();
    let title = before["title"].as_str().ok_or("Owned Files title")?;
    let (x, y) = origin(f, title)?;
    save(
        &f.options.output.join("focus-before-click.json"),
        &json!({"files":state(f,qml)?,"tree":serde_json::from_str::<Value>(&f.sway(&["-t","get_tree","-r"])?)?,
                "target":at,"surfaceOrigin":[x,y]}),
    )?;
    f.cursor(
        x + at["x"].as_f64().ok_or("Copied row x")?.round() as i64,
        y + at["y"].as_f64().ok_or("Copied row y")?.round() as i64,
    )?;
    f.pointer("m 1 1\np\n")?;
    pause(60);
    f.pointer("r\n")?;
    Ok(())
}

pub(super) fn await_focus(f: &mut Fixture, qml: &Path) -> Result<()> {
    wait_true("actual native Files focus after physical row click", || {
        let current = state(f, qml)?;
        let title = current["title"].as_str().ok_or("Files title")?;
        let tree: Value = serde_json::from_str(&f.sway(&["-t", "get_tree", "-r"])?)?;
        save(
            &f.options.output.join("focus-readiness.json"),
            &json!({"files":current,"tree":tree}),
        )?;
        Ok(focused(&tree, title))
    })?;
    Ok(())
}

pub(super) fn undo(f: &mut Fixture, qml: &Path) -> Result<()> {
    wait_true(
        "actual Files content focus after physical row click",
        || Ok(state(f, qml)?["contentFocus"] == true),
    )?;
    save(
        &f.options.output.join("before-keyboard.json"),
        &json!({"files":state(f,qml)?,"tree":serde_json::from_str::<Value>(&f.sway(&["-t","get_tree","-r"])?)?,
                "physicalCommand":["wtype","-M","ctrl","-k","z","-m","ctrl"]}),
    )?;
    f.call("wtype", &["-M", "ctrl", "-k", "z", "-m", "ctrl"])?;
    wait_true("physical Ctrl+Z completed one Copy Undo", || {
        let current = state(f, qml)?;
        Ok(current["working"] == false
            && job(&current, "undo")
                .is_some_and(|item| item["state"] == "complete" && item["completed"] == 1))
    })?;
    Ok(())
}
