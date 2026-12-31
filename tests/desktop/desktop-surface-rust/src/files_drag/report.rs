use super::*;

pub(super) fn job_history(
    f: &mut Fixture,
    folder: &std::path::Path,
    qml: &std::path::Path,
    gtk: bool,
    ledger: &Ledger,
) -> Result<()> {
    wait_true("complete expected file-job ledger", || {
        Ok(state(f, qml)?["jobs"]
            .as_array()
            .is_some_and(|jobs| jobs.len() == ledger.expected_jobs)
            && state(f, qml)?["working"] == false)
    })?;
    let final_state = state(f, qml)?;
    require(
        final_state["canUndo"] == true,
        "Eligible native Copy did not retain recoverable Undo history",
    )?;
    require(
        !folder.join("move-only.txt").exists()
            && (gtk || !folder.join("link-only.txt").exists())
            && !folder.join("escape.txt").exists()
            && !folder.join("non-uri.txt").exists(),
        "Rejected offers caused delayed filesystem side effects",
    )?;
    require(
        final_state["jobs"]
            .as_array()
            .is_some_and(|jobs| jobs.len() == ledger.expected_jobs),
        format!("Rejected offers started file jobs: {final_state}"),
    )?;
    Ok(())
}

pub(super) fn retained(
    f: &mut Fixture,
    gtk: bool,
    peer_qml: &std::path::Path,
    ledger: &Ledger,
) -> Result<()> {
    for (path, expected) in &ledger.source_snapshots {
        require(
            fs::read_to_string(path)? == *expected,
            "Native offer changed original source bytes",
        )?;
    }
    if gtk {
        require(
            peer(f, peer_qml)?["deleteRequests"] == 0,
            "GTK source received destructive delete request",
        )?;
    }
    Ok(())
}

pub(super) fn write(f: &mut Fixture, qml: &std::path::Path, ledger: &Ledger) -> Result<()> {
    save(
        &f.options.output.join("acceptance.json"),
        &json!({"cases":ledger.results,"files":state(f,qml)?,"backend":f.options.sway,"assets":f.assets}),
    )?;
    f.screenshot("final.png", false)?;
    println!(
        "PASS four Files views native URI Copy offers and incoming Copy/rejected Move/Link with real \
            file-job/source checks"
    );
    Ok(())
}
