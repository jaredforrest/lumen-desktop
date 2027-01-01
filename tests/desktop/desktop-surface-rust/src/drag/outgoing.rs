use super::*;

pub(super) fn escape(
    f: &mut Fixture,
    document: &std::path::Path,
    desktop: &std::path::Path,
    peer: &std::path::Path,
) -> Result<Value> {
    let status = state(f, desktop)?;
    require(
        status["external"] == false && mask(&status) == 2,
        "Forged tick activated desktop drag",
    )?;
    let original_layout = status["layout"].clone();
    if !f.options.skip_native_escape {
        gesture(f, (desktop, peer), (1360, 180), (-800, 150), true)?;
        wait_true(
            "Native Escape",
            || Ok(state(f, desktop)?["native"] == false),
        )?;
        require(
            state(f, desktop)?["layout"] == original_layout
                && received(&state(f, peer)?).is_empty()
                && fs::read_to_string(document)? == "desktop original",
            "Escape altered native drag state",
        )?;
    }
    Ok(original_layout)
}

pub(super) fn single(
    f: &mut Fixture,
    document: &std::path::Path,
    desktop: &std::path::Path,
    peer: &std::path::Path,
    original_layout: &Value,
) -> Result<()> {
    gesture(f, (desktop, peer), (1360, 180), (-800, 150), false)?;
    wait_true("Desktop to peer offer", || {
        Ok(received(&state(f, peer)?) == vec![uri(document)])
    })?;
    require(
        state(f, desktop)?["layout"] == *original_layout
            && fs::read_to_string(document)? == "desktop original",
        "Native offer altered original",
    )?;
    Ok(())
}

pub(super) fn multiple(
    f: &mut Fixture,
    folder: &std::path::Path,
    document: &std::path::Path,
    (desktop, peer): (&std::path::Path, &std::path::Path),
    original_layout: &Value,
) -> Result<()> {
    ipc(f, peer, "clear")?;
    ipc(f, desktop, "selectAll")?;
    gesture(f, (desktop, peer), (1360, 180), (-800, 150), false)?;
    wait_true("Multi-item offer", || {
        Ok(received(&state(f, peer)?).len() == 2)
    })?;
    let mut actual = received(&state(f, peer)?);
    actual.sort();
    let mut expected = vec![uri(document), uri(folder)];
    expected.sort();
    require(
        actual == expected && state(f, desktop)?["layout"] == *original_layout,
        "Multi-item offer changed originals",
    )?;
    Ok(())
}
