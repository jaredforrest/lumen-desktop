use super::*;
pub(super) fn capture_versions(
    first: &mut Provider,
    source: &Path,
) -> Result<(String, Value, Value)> {
    first.cmd("document.setText", json!({"text":ORIGINAL}))?;
    first.cmd("file.save", json!({"path":source}))?;
    let source_hash = digest(source)?;
    let original_id = capture(first, "Original captured version")?["versions"][0]["id"].clone();
    ensure(
        first.cmd("file.info", json!({}))?["dirty"] == false,
        "Capture changed clean state",
    )?;
    first.cmd("caret.docEnd", json!({}))?;
    first.cmd("text.insert", json!({"text":" Newer unsaved marker"}))?;
    let newer_id = capture(first, "Unsaved snapshot")?["versions"][0]["id"].clone();
    ensure(
        newer_id != original_id
            && first.cmd("file.info", json!({}))?["dirty"] == true
            && digest(source)? == source_hash,
        "Capture changed dirty/source facts",
    )?;
    Ok((source_hash, original_id, newer_id))
}
pub(super) fn reopen(
    second: &mut Provider,
    checks: &mut Vec<&'static str>,
    source: &Path,
    original_id: &Value,
    newer_id: Value,
) -> Result<()> {
    second.cmd("file.open", json!({"path":source}))?;
    let rows = owner(second)?;
    ensure(
        rows["versions"]
            .as_array()
            .is_some_and(|r| r.len() == 2 && r[0]["id"] == newer_id && r[1]["id"] == *original_id),
        "Persistent versions changed",
    )?;
    ensure(
        second.cmd("file.history", json!({"action":"preview","id":newer_id}))?["text"]
            .as_str()
            .is_some_and(|s| s.contains("Newer unsaved marker")),
        "Persistent preview missing",
    )?;
    checks.push("Independent process reopens complete history and preview");
    Ok(())
}
pub(super) fn dirty(
    second: &mut Provider,
    checks: &mut Vec<&'static str>,
    source: &Path,
    source_hash: &str,
    original_id: &Value,
) -> Result<(String, Value)> {
    second.cmd("caret.docEnd", json!({}))?;
    second.cmd(
        "text.insert",
        json!({"text":" Newer unsaved working state"}),
    )?;
    let before = text(second)?;
    let restore = request(&owner(second)?, &original_id);
    second.refusal(restore.clone(), "confirm replacement")?;
    ensure(
        text(second)? == before && digest(source)? == source_hash,
        "Refused restore changed content",
    )?;
    checks.push("Dirty restore requires explicit consent");
    Ok((before, restore))
}
pub(super) fn restore(
    second: &mut Provider,
    checks: &mut Vec<&'static str>,
    mut restore: Value,
    before: &str,
) -> Result<()> {
    restore["allowDiscard"] = json!(true);
    second.cmd("file.history", restore.clone())?;
    ensure(
        text(second)? == ORIGINAL
            && second.cmd("file.info", json!({}))?["dirty"] == true
            && owner(second)?["versions"][0]["label"] == "Before restore",
        "Restore recovery/state incorrect",
    )?;
    second.cmd("edit.undo", json!({}))?;
    ensure(text(second)? == before, "Undo lost replaced edits")?;
    checks.push("Restore captures Before restore and Undo preserves edits");
    Ok(())
}
pub(super) fn stale(
    second: &mut Provider,
    checks: &mut Vec<&'static str>,
    before: String,
    original_id: &Value,
) -> Result<()> {
    let mut restore = request(&owner(second)?, &json!("not-a-version"));
    restore["allowDiscard"] = json!(true);
    second.command_budget("file.history", restore.clone(), true, META)?;
    ensure(text(second)? == before, "Invalid ID changed content")?;
    checks.push("Invalid version identity preserves working content");
    restore["id"] = original_id.clone();
    second.cmd("text.insert", json!({"text":" Changed after capture"}))?;
    let current = text(second)?;
    second.refusal(restore, "captured document changed")?;
    ensure(text(second)? == current, "Stale restore changed content")?;
    checks.push("Captured revision refuses later edits");
    Ok(())
}
