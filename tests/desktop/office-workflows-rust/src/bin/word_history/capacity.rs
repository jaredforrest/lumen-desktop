use super::*;
pub(super) fn capacity(
    o: &Options,
    source: &Path,
    archive: &Path,
    facts: &mut Vec<Value>,
) -> Result<Vec<&'static str>> {
    let mut p = Provider::start(&o.writer, &o.output, 0)?;
    // This explicit 32 MiB capacity corpus is not a responsiveness benchmark.
    // Retain the ordinary ten-second protocol deadline everywhere else, and
    // keep large-document calls bounded under slower hosted CPUs.
    p.timeout = Duration::from_secs(45);
    p.cmd("document.setText", json!({"text":ORIGINAL}))?;
    p.cmd("file.save", json!({"path":source}))?;
    let source_hash = digest(source)?;
    let retained = evict(&mut p, source, archive, &source_hash)?;
    let saved = fs::read(archive)?;
    let before = large_content(&mut p)?;
    capture_refusal(&mut p, source, archive, &source_hash, &saved)?;
    restore_refusal(
        &mut p,
        source,
        archive,
        &source_hash,
        &saved,
        retained,
        &before,
    )?;
    archive_refusal(&mut p, source, archive, &source_hash, &saved)?;
    p.close()?;
    facts.append(&mut p.facts);
    Ok(vec![
        "Byte cap evicts oldest full snapshot before count limit",
        "Oversized single capture preserves retained archive/source",
        "Restore refuses when Before restore cannot protect oversized edits",
        "Oversized disk archive refuses before parsing",
    ])
}
fn evict(
    p: &mut Provider,
    source: &Path,
    archive: &Path,
    source_hash: &str,
) -> Result<Value> {
    let mut first = Value::Null;
    let mut value = Value::Null;
    for index in 0..2 {
        p.cmd(
            "document.setText",
            json!({"text":index.to_string().repeat(17*1024*1024)}),
        )?;
        value = capture(p, &format!("Capacity capture {index}"))?;
        if index == 0 {
            first = value["versions"][0]["id"].clone();
        }
    }
    ensure(
        value["versions"].as_array().is_some_and(|r| r.len() == 1)
            && value["versions"][0]["id"] != first
            && archive.metadata()?.len() <= 32 * 1024 * 1024
            && digest(source)? == source_hash,
        "Byte-cap eviction failed",
    )?;
    let retained = value["versions"][0]["id"].clone();
    Ok(retained)
}
fn large_content(p: &mut Provider) -> Result<String> {
    let large = "X".repeat(32 * 1024 * 1024);
    p.cmd("document.setText", json!({"text":large}))?;
    ensure(
        p.cmd("file.info", json!({}))?["dirty"] == true,
        "Large working state not dirty",
    )?;
    let before = content(p)?;
    ensure(
        before == hash(large.as_bytes()),
        "Large content query incomplete",
    )?;
    Ok(before)
}
// Only this content query may exceed the unchanged 8 MiB metadata budget.
fn content(p: &mut Provider) -> Result<String> {
    let v = p.command_budget("document.text", json!({}), false, 34 * 1024 * 1024)?;
    Ok(hash(
        v["text"].as_str().ok_or("Large text missing")?.as_bytes(),
    ))
}
fn capture_refusal(
    p: &mut Provider,
    source: &Path,
    archive: &Path,
    source_hash: &str,
    saved: &[u8],
) -> Result<()> {
    p.refusal(
        json!({"action":"capture","label":"Oversized single snapshot"}),
        "one snapshot exceeds",
    )?;
    ensure(
        fs::read(archive)? == saved && digest(source)? == source_hash,
        "Oversized capture changed retained bytes",
    )?;
    Ok(())
}
fn restore_refusal(
    p: &mut Provider,
    source: &Path,
    archive: &Path,
    source_hash: &str,
    saved: &[u8],
    retained: Value,
    before: &str,
) -> Result<()> {
    let mut restore = request(&owner(p)?, &retained);
    restore["allowDiscard"] = json!(true);
    p.refusal(restore, "one snapshot exceeds")?;
    ensure(
        fs::read(archive)? == saved
            && content(p)? == before
            && p.cmd("file.info", json!({}))?["dirty"] == true
            && digest(source)? == source_hash,
        "Failed recovery changed working state",
    )?;
    Ok(())
}
fn archive_refusal(
    p: &mut Provider,
    source: &Path,
    archive: &Path,
    source_hash: &str,
    saved: &[u8],
) -> Result<()> {
    fs::write(archive, vec![b' '; 32 * 1024 * 1024 + 1])?;
    p.refusal(json!({"action":"list"}), "exceeds 32 MiB")?;
    fs::write(archive, &saved)?;
    ensure(
        archive.metadata()?.permissions().mode() & 0o777 == 0o600 && digest(source)? == source_hash,
        "Oversized archive refusal changed source/permissions",
    )?;
    Ok(())
}
