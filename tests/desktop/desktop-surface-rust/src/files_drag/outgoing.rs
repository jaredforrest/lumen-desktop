use super::*;

pub(super) fn select(
    f: &mut Fixture,
    source: &std::path::Path,
    qml: &std::path::Path,
    peer_qml: &std::path::Path,
    mode: &str,
) -> Result<Value> {
    f.ipc(qml, "filesDragTest", "mode", &[mode])?;
    f.ipc(qml, "filesDragTest", "selectAll", &[])?;
    wait_true("visible source delegate", || {
        Ok(state(f, qml)?["points"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["path"] == source.display().to_string() && r["at"].is_object())
        }))
    })?;
    let before = state(f, qml)?;
    save(
        &f.options.output.join(format!("{mode}-before.json")),
        &json!({"files":before,"peer":peer(f,peer_qml)?,
                "tree":serde_json::from_str::<Value>(&f.sway(&["-t","get_tree"])?)?}),
    )?;
    f.screenshot(&format!("{mode}-before.png"), false)?;
    Ok(before)
}

pub(super) fn drag(
    f: &mut Fixture,
    source: &std::path::Path,
    peer_qml: &std::path::Path,
    before: &Value,
) -> Result<()> {
    let at = &before["points"]
        .as_array()
        .ok_or("source geometry")?
        .iter()
        .find(|r| r["path"] == source.display().to_string())
        .ok_or("source row")?["at"];
    peer_command(f, peer_qml, "clear", &[])?;
    let (files_x, files_y) = origin(f, "Files — Files")?;
    let (peer_x, peer_y) = origin(f, "FilesDropPeer")?;
    gesture(
        f,
        files_x + at["x"].as_f64().ok_or("source x")?.round() as i64,
        files_y + at["y"].as_f64().ok_or("source y")?.round() as i64,
        peer_x + 400,
        peer_y + 450,
    )?;
    Ok(())
}

pub(super) fn receive(
    f: &mut Fixture,
    qml: &std::path::Path,
    peer_qml: &std::path::Path,
    mode: &str,
) -> Result<Value> {
    save(
        &f.options.output.join(format!("{mode}-after.json")),
        &json!({"files":state(f,qml)?,"peer":peer(f,peer_qml)?}),
    )?;
    f.screenshot(&format!("{mode}-after.png"), false)?;
    wait_true("actual native multi-file URI offer", || {
        Ok(peer(f, peer_qml)?["received"]
            .as_array()
            .is_some_and(|r| r.len() == 2))
    })?;
    wait_true("actual receiver file reads", || {
        Ok(peer(f, peer_qml)?["consumed"]
            .as_array()
            .is_some_and(|rows| rows.len() == 2))
    })?;
    let received = peer(f, peer_qml)?;
    Ok(received)
}

pub(super) fn verify_peer(expected: &[String], mode: &str, received: &Value) -> Result<()> {
    let mut actual = received["rawReceived"]
        .as_str()
        .ok_or("raw native URI MIME payload")?
        .lines()
        .map(|r| r.trim_end_matches('\r').to_owned())
        .collect::<Vec<_>>();
    actual.sort();
    let mut sorted = expected.to_vec();
    sorted.sort();
    require(
        actual == sorted && received["receiveAction"] == 1,
        format!("{mode}: native URI/action mismatch: {received}"),
    )?;
    let mut texts = received["consumed"]
        .as_array()
        .ok_or("Receiver content receipts")?
        .iter()
        .filter_map(|row| row["text"].as_str())
        .collect::<Vec<_>>();
    texts.sort();
    require(
        texts == vec!["original outbound bytes", "second outbound bytes"]
            && received["consumerError"] == "",
        format!("{mode}: receiver could not read offered file contents: {received}"),
    )?;
    Ok(())
}

pub(super) fn verify_source(
    f: &mut Fixture,
    source: &std::path::Path,
    second: &std::path::Path,
    qml: &std::path::Path,
) -> Result<()> {
    require(
        fs::read_to_string(source)? == "original outbound bytes"
            && fs::read_to_string(second)? == "second outbound bytes",
        "Outbound native drag changed source files",
    )?;
    wait_true("Files native drag completion", || {
        Ok(state(f, qml)?["dragging"] == false)
    })?;
    Ok(())
}

pub(super) fn outbound(
    f: &mut Fixture,
    (source, second): (&std::path::Path, &std::path::Path),
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    expected: &[String],
    ledger: &mut Ledger,
) -> Result<()> {
    for mode in ["list", "grid", "columns", "gallery"] {
        let before = select(f, source, qml, peer_qml, mode)?;

        drag(f, source, peer_qml, &before)?;

        let received = receive(f, qml, peer_qml, mode)?;

        verify_peer(expected, mode, &received)?;

        verify_source(f, source, second, qml)?;

        ledger
            .results
            .push(json!({"case":"outbound","view":mode,"peer":received,"source_retained":true}));
    }
    Ok(())
}
