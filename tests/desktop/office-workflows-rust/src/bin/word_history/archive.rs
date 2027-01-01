use super::*;
pub(super) fn lock(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let lock = File::open(archive.parent().ok_or("Archive parent")?.join("lock"))?;
    ensure(
        lock.try_lock().is_ok(),
        "Fixture lock failed",
    )?;
    second.refusal(json!({"action":"list"}), "another history operation")?;
    drop(lock);
    checks.push("Concurrent owner causes bounded busy refusal");
    Ok(())
}
pub(super) fn special_entry(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let saved = fs::read(archive)?;
    fs::remove_file(archive)?;
    let name = std::ffi::CString::new(archive.as_os_str().as_encoded_bytes())?;
    ensure(
        // SAFETY: The local CString owns the terminated FIFO path through mkfifo.
        unsafe { libc::mkfifo(name.as_ptr(), 0o600) } == 0,
        "Fixture FIFO creation failed",
    )?;
    let start = Instant::now();
    second.command_budget("file.history", json!({"action":"list"}), true, META)?;
    ensure(
        start.elapsed() < Duration::from_secs(2),
        "Special entry blocked",
    )?;
    fs::remove_file(archive)?;
    fs::write(archive, &saved)?;
    checks.push("Special archive entry refuses without blocking");
    fs::set_permissions(archive, fs::Permissions::from_mode(0o644))?;
    second.refusal(json!({"action":"list"}), "private")?;
    ensure(
        fs::read(archive)? == saved,
        "Private permission refusal changed archive",
    )?;
    fs::set_permissions(archive, fs::Permissions::from_mode(0o600))?;
    checks.push("Overly readable archive refuses without silent repair");
    Ok(())
}
pub(super) fn protect(second: &mut Provider, archive: &Path) -> Result<()> {
    second.cmd("file.encrypt", json!({"password":PASSWORD}))?;
    capture(second, "Protected complete history")?;
    let encrypted = fs::read(archive)?;
    ensure(
        encrypted.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1])
            && !encrypted
                .windows(ORIGINAL.len())
                .any(|w| w == ORIGINAL.as_bytes())
            && !encrypted
                .windows(26)
                .any(|w| w == b"Protected complete history"),
        "Archive not completely protected",
    )?;
    Ok(())
}
pub(super) fn reopen(
    o: &Options,
    (source, archive): (&Path, &Path),
    original_id: Value,
    facts: &mut Vec<Value>,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let mut third = Provider::start(&o.writer, &o.output, 2)?;
    third.cmd("file.open", json!({"path":source}))?;
    third.command_budget("file.history", json!({"action":"list"}), true, META)?;
    let value = third.cmd(
        "file.history",
        json!({"action":"list","historyPassword":PASSWORD}),
    )?;
    ensure(
        value["protected"] == true
            && value["versions"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"] == original_id)),
        "Reopened protection access failed",
    )?;
    third.cmd(
        "file.history",
        json!({"action":"capture","label":"Protection retained","historyPassword":PASSWORD}),
    )?;
    ensure(
        fs::read(archive)?.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        "Capture stripped protection",
    )?;
    third.close()?;
    facts.append(&mut third.facts);
    checks.push("Capture-time password reopens history and later capture retains encryption");
    Ok(())
}
