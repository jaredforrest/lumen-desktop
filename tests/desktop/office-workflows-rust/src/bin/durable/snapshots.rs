use super::*;
pub(super) fn prepare(first: &mut Provider, o: &Options, source: &Path) -> Result<()> {
    first.cmd("file.new", json!({}))?;
    edit(first, &o.app, ORIGINAL)?;
    if o.app == "sheet" {
        first.cmd("cell.set", json!({"cell":"B1","input":"=1+2"}))?;
    } else {
        first.cmd(
            "file.properties",
            json!({"comments":"Retained structured presentation metadata"}),
        )?;
    }
    first.cmd("file.saveAs", json!({"path":source}))?;
    Ok(())
}
pub(super) fn capture_versions(
    first: &mut Provider,
    o: &Options,
    source: &Path,
    archive: &Path,
    source_hash: &str,
) -> Result<(Value, Value, Value)> {
    let original = projection(first, archive)?;
    let original_id = capture(first, "Original captured version")?["versions"][0]["id"].clone();
    ensure(
        inspect(first)?["dirty"] == false,
        "Capture changed clean state",
    )?;
    edit(first, &o.app, "Newer unsaved marker")?;
    let newer = projection(first, archive)?;
    let newer_id = capture(first, "Unsaved snapshot")?["versions"][0]["id"].clone();
    ensure(
        newer != original
            && newer_id != original_id
            && inspect(first)?["dirty"] == true
            && digest(source)? == source_hash,
        "Capture changed dirty/source facts",
    )?;
    Ok((original, original_id, newer_id))
}
pub(super) fn verify_versions(
    second: &mut Provider,
    source: &Path,
    original_id: &Value,
    newer_id: &Value,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    second.cmd("file.open", json!({"path":source}))?;
    let rows = owner(second)?;
    ensure(
        rows["versions"].as_array().is_some_and(|rows| {
            rows.iter().any(|r| r["id"] == *original_id)
                && rows.iter().any(|r| r["id"] == *newer_id)
        }),
        "Persistent capture identities changed",
    )?;
    ensure(
        second.cmd("file.history", json!({"action":"preview","id":newer_id}))?["text"]
            .as_str()
            .is_some_and(|s| s.contains("Newer unsaved marker")),
        "Reopened preview missing",
    )?;
    checks.push("Independent provider process reopens retained identities and preview");
    Ok(())
}
pub(super) fn refuse_dirty(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
    o: &Options,
    source: &Path,
    source_hash: &str,
    original_id: &Value,
) -> Result<(Value, Value)> {
    edit(second, &o.app, "Newer unsaved working state")?;
    let before = projection(second, archive)?;
    let restore = request(&owner(second)?, original_id);
    second.command_budget("file.history", restore.clone(), true, META)?;
    ensure(
        projection(second, archive)? == before && digest(source)? == source_hash,
        "Refused dirty restore changed content/source",
    )?;
    checks.push("Dirty restore requires explicit consent and preserves full working projection");
    Ok((before, restore))
}
pub(super) fn restore(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
    mut restore: Value,
    original: Value,
    before: &Value,
) -> Result<()> {
    restore["allowDiscard"] = json!(true);
    second.cmd("file.history", restore)?;
    let rows = owner(second)?;
    ensure(
        rows["versions"][0]["label"] == "Before restore",
        "Missing Before restore snapshot",
    )?;
    ensure(
        second.cmd(
            "file.history",
            json!({"action":"preview","id":rows["versions"][0]["id"]}),
        )?["text"]
            .as_str()
            .is_some_and(|s| s.contains("Newer unsaved working state")),
        "Before restore lost replaced edits",
    )?;
    ensure(
        projection(second, archive)? == original && inspect(second)?["dirty"] == true,
        "Restored complete working projection differs",
    )?;
    second.cmd("edit.undo", json!({}))?;
    ensure(
        projection(second, archive)? == *before,
        "Undo lost complete replaced working projection",
    )?;
    checks.push("Restore publishes Before restore before mutation and Undo retains the full model");
    Ok(())
}
pub(super) fn stale(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
    o: &Options,
    before: Value,
    original_id: &Value,
) -> Result<()> {
    let mut invalid = request(&owner(second)?, &json!("not-a-version"));
    invalid["allowDiscard"] = json!(true);
    second.command_budget("file.history", invalid, true, META)?;
    ensure(
        projection(second, archive)? == before,
        "Invalid identity changed working projection",
    )?;
    checks.push("Invalid version identity preserves working projection");
    let mut stale = request(&owner(second)?, original_id);
    stale["allowDiscard"] = json!(true);
    edit(second, &o.app, "Changed after captured restore request")?;
    let current = projection(second, archive)?;
    second.command_budget("file.history", stale, true, META)?;
    ensure(
        projection(second, archive)? == current,
        "Stale revision changed working projection",
    )?;
    checks.push("Captured revision rejects later edits without replacing their full projection");
    Ok(())
}
