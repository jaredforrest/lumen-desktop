use super::*;

pub(super) fn journal(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    let events = f.options.output.join("projection-layout-events.log");
    let subscriber = f.launch(
        std::path::Path::new("swaymsg"),
        &["-r", "-m", "-t", "subscribe", "[\"tick\"]"],
        "projection-layout-events.log",
    )?;
    wait_true("real layout journal initial subscription event", || {
        let bytes = fs::read(&events)?;
        require(bytes.len() < 65536, "Gesture subscription journal bound")?;
        Ok(std::str::from_utf8(&bytes)?.lines().any(|line| {
            serde_json::from_str::<Value>(line)
                .is_ok_and(|row| row["first"] == true && row["payload"] == "")
        }))
    })?;
    Ok((events, subscriber))
}

pub(super) fn drag_edge(
    f: &mut Fixture,
    id: u64,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    resized: &Value,
    events: &std::path::Path,
) -> Result<Vec<Value>> {
    let before = f.tree()?;
    let start = (
        number(resized, "rect", "x")? + number(resized, "rect", "width")? - 50,
        frame(resized)?.1,
    );
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (0, 500),
        true,
    )?;
    f.call(
        "swaymsg",
        &["-t", "send_tick", "projection-gesture-off-origin-barrier"],
    )?;
    wait_true("layout journal covers full off-origin dwell", || {
        Ok(fs::read_to_string(events)?.contains("projection-gesture-off-origin-barrier"))
    })?;
    raw(f, "off-origin-edge-suppression", &before)?;
    let off_events = layout_events(events)?;
    save(
        &f.options.output.join("off-origin-edge-events.json"),
        &json!({"events":off_events,"target":view(f,id)?}),
    )?;
    Ok(off_events)
}

pub(super) fn verify_suppressed(
    f: &mut Fixture,
    id: u64,
    off_events: &[Value],
    resized: &Value,
) -> Result<()> {
    require(
        !off_events
            .iter()
            .any(|e| e["id"] == id && (e["phase"] == "preview" || e["phase"] == "commit"))
            && view(f, id)?["lumen_state"]["filled"] == false
            && view(f, id)?["lumen_all_desktops"]["origin_workspace"]
                == resized["lumen_all_desktops"]["origin_workspace"]
            && focused(f)? == id
            && current_workspace(f)?["name"] == "2",
        "Off-origin edge gesture previewed/committed a structural layout action",
    )?;
    Ok(())
}

pub(super) fn drag_origin(
    f: &mut Fixture,
    id: u64,
    original: &Value,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    events: &std::path::Path,
) -> Result<Vec<Value>> {
    request(f, &format!("workspace {original}"), None)?;
    request(f, &format!("[con_id={id}] move position 300 200"), None)?;
    let normal = view(f, id)?;
    let start = (
        number(&normal, "rect", "x")? + number(&normal, "rect", "width")? - 50,
        frame(&normal)?.1,
    );
    gesture(
        f,
        DragInput {
            pointer,
            log,
            serial,
        },
        start,
        (0, 500),
        true,
    )?;
    f.call(
        "swaymsg",
        &["-t", "send_tick", "projection-gesture-origin-barrier"],
    )?;
    wait_true("layout journal covers ordinary origin gesture", || {
        Ok(fs::read_to_string(events)?.contains("projection-gesture-origin-barrier"))
    })?;
    let normal_events = layout_events(events)?;
    Ok(normal_events)
}

pub(super) fn verify_commit(
    f: &mut Fixture,
    id: u64,
    normal_events: &[Value],
    subscriber: usize,
) -> Result<()> {
    save(
        &f.options.output.join("ordinary-origin-edge-events.json"),
        &json!({"events":normal_events,"tree":f.tree()?}),
    )?;
    require(
        normal_events
            .iter()
            .any(|e| e["id"] == id && e["phase"] == "preview")
            && normal_events
                .iter()
                .any(|e| e["id"] == id && e["phase"] == "commit"),
        "Ordinary origin edge gesture must still preview and commit",
    )?;
    require(
        f.processes[subscriber].alive()?,
        "Layout event observer exited",
    )?;
    Ok(())
}

pub(super) fn edge_gestures(
    f: &mut Fixture,
    id: u64,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    original: &Value,
    resized: &Value,
) -> Result<()> {
    let (events, subscriber) = journal(f)?;

    let off_events = drag_edge(
        f,
        id,
        DragInput {
            pointer,
            log,
            serial,
        },
        resized,
        &events,
    )?;

    verify_suppressed(f, id, &off_events, resized)?;

    let normal_events = drag_origin(
        f,
        id,
        original,
        DragInput {
            pointer,
            log,
            serial,
        },
        &events,
    )?;

    verify_commit(f, id, &normal_events, subscriber)?;

    Ok(())
}
