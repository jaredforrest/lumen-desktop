use super::*;

pub(super) fn inventory_proof(mut f: Fixture, target: Value, source: Value) -> Result<()> {
    let (client, unsupported_id) = inventory::launch_unsupported(&mut f)?;

    inventory::commit_supported(&mut f, &source, &target)?;

    inventory::fallback(&mut f, &unsupported_id)?;

    let (before, pending) = inventory::restore_source(&mut f, &source, &target)?;

    inventory::transient_membership(&mut f, &client)?;

    let after = inventory::restore_inventory(&mut f, &source, &before)?;

    inventory::reject_old_preview(&mut f, &source, &before, &after, &pending)?;

    inventory::retry(&mut f, &target)?;

    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":["exact native group survives unrelated unsupported managed \
            client","unsupported focused source preserves QObject fallback","observed membership ABA restores digest \
            but advances revision","old preview refused without fallback or target activation","fresh preview after \
            refusal succeeds"],"scope":"Actual owned native clients with one intentionally unregistered application \
            ID; no XWayland or alias-provider claim"}),
    )?;
    // Stop clients and the desktop before their owned compositor. This avoids
    // manufacturing a broken-Wayland diagnostic during successful teardown.
    for process in f.processes.iter_mut().rev() {
        process.stop()?;
    }
    Ok(())
}
pub(super) fn baseline(mut f: Fixture, desktop: usize, second: Value, other: Value) -> Result<()> {
    setup::baseline_restart(&mut f, desktop, &second, &other)?;

    let decision = select(&f)?;
    save(
        &f.options.output.join("baseline-captured-decision.json"),
        &decision,
    )?;
    physical(&f, "Return")?;
    wait_true(
        "BASELINE exact duplicate-title second native window after shell restart",
        || {
            save(
                &f.options.output.join("baseline-native-after-commit.json"),
                &f.tree()?,
            )?;
            save(
                &f.options.output.join("baseline-switcher-after-commit.json"),
                &state(&f)?,
            )?;
            Ok(focused(&f)?["id"] == second)
        },
    )?;
    save(
        &f.options.output.join("baseline-unexpected-pass.json"),
        &json!({"passed":true,"scope":"Old-title-path diagnostic unexpectedly selected exact target; this is not full \
            window MRU acceptance"}),
    )?;
    Ok(())
}
