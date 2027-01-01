use super::*;

pub(super) fn conflict(
    f: &mut Fixture,
    folder: &std::path::Path,
    incoming: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    ledger: &mut Ledger,
) -> Result<()> {
    let collision = incoming.join("collision.txt");
    fs::write(&collision, "incoming collision")?;
    fs::write(folder.join("collision.txt"), "original destination")?;
    let receipt = offer(
        f,
        (qml, peer_qml),
        "conflict-skip",
        crate::files_drag::Transfer {
            payload: &file_uri(&collision),
            mime: "text/uri-list",
            action: 1,
        },
        crate::files_drag::DropPlan::default(),
    )?;
    ledger.expected_jobs += 1;
    wait_true("conflict job completed", || {
        Ok(state(f, qml)?["jobs"]
            .as_array()
            .is_some_and(|jobs| jobs.len() == ledger.expected_jobs)
            && state(f, qml)?["working"] == false)
    })?;
    require(
        fs::read_to_string(folder.join("collision.txt"))? == "original destination",
        "Drop conflict overwrote destination",
    )?;
    ledger
        .source_snapshots
        .push((collision, "incoming collision".into()));
    ledger.results.push(receipt);
    Ok(())
}

pub(super) fn create(
    f: &mut Fixture,
    folder: &std::path::Path,
    qml: &std::path::Path,
) -> Result<PathBuf> {
    let destination = folder.join("Destination");
    fs::create_dir(&destination)?;
    f.ipc(qml, "filesDragTest", "mode", &["list"])?;
    f.ipc(qml, "filesDragTest", "refresh", &[])?;
    wait_true("actual folder target", || {
        let current = state(f, qml)?;
        save(&f.options.output.join("folder-readiness.json"), &current)?;
        Ok(current["busy"] == false
            && current["targets"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["folder"] == destination.display().to_string()
                        && row["visible"] == true
                        && row["enabled"] == true
                })
            }))
    })?;
    Ok(destination)
}

pub(super) fn drop_into_folder(
    f: &mut Fixture,
    (folder, incoming): (&std::path::Path, &std::path::Path),
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    ledger: &mut Ledger,
    destination: &std::path::Path,
) -> Result<()> {
    for (label, spring) in [("folder-target", false), ("spring-target", true)] {
        let original = incoming.join(format!("{label}.txt"));
        let text = format!("payload {label}");
        fs::write(&original, &text)?;
        let receipt = offer(
            f,
            (qml, peer_qml),
            label,
            crate::files_drag::Transfer {
                payload: &file_uri(&original),
                mime: "text/uri-list",
                action: 1,
            },
            crate::files_drag::DropPlan {
                target: Some(destination),
                cancel: false,
                spring: if spring { Some(destination) } else { None },
            },
        )?;
        ledger.expected_jobs += 1;
        wait_true("folder destination copy", || {
            Ok(destination.join(format!("{label}.txt")).exists()
                && state(f, qml)?["working"] == false)
        })?;
        require(
            fs::read_to_string(destination.join(format!("{label}.txt")))? == text
                && !folder.join(format!("{label}.txt")).exists(),
            "Native folder target copied to wrong destination",
        )?;
        ledger.source_snapshots.push((original, text));
        ledger.results.push(receipt);
    }
    Ok(())
}
