use super::*;
pub(super) fn lock(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let lock = File::open(archive.parent().ok_or("Archive parent")?.join("lock"))?;
    ensure(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
        "Fixture lock unavailable",
    )?;
    second.refusal(json!({"action":"list"}), "another history operation")?;
    drop(lock);
    checks.push("Concurrent archive owner causes a bounded busy refusal");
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
        unsafe { libc::mkfifo(name.as_ptr(), 0o600) } == 0,
        "Fixture FIFO unavailable",
    )?;
    let started = Instant::now();
    second.command_budget("file.history", json!({"action":"list"}), true, META)?;
    ensure(
        started.elapsed() < Duration::from_secs(2),
        "Special archive blocked",
    )?;
    fs::remove_file(archive)?;
    fs::write(archive, &saved)?;
    checks.push("Special archive entry refuses without blocking");
    fs::set_permissions(archive, fs::Permissions::from_mode(0o644))?;
    second.refusal(json!({"action":"list"}), "private")?;
    ensure(
        fs::read(archive)? == saved,
        "Private permissions refusal changed archive",
    )?;
    fs::set_permissions(archive, fs::Permissions::from_mode(0o600))?;
    checks.push("Overly readable archive refuses without silent repair");
    Ok(())
}
pub(super) fn protect(second: &mut Provider, archive: &Path) -> Result<()> {
    second.cmd(
        "file.history",
        json!({"action":"capture","label":"Protected complete history","historyPassword":PASSWORD}),
    )?;
    let encrypted = fs::read(archive)?;
    ensure(
        encrypted.starts_with(b"LUMENHST1")
            && !encrypted
                .windows(ORIGINAL.len())
                .any(|w| w == ORIGINAL.as_bytes())
            && !encrypted
                .windows(26)
                .any(|w| w == b"Protected complete history"),
        "Whole archive protection missing",
    )?;
    Ok(())
}
pub(super) fn reopen(
    o: &Options,
    source: &Path,
    archive: &Path,
    original_id: &Value,
    facts: &mut Vec<Value>,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let mut third = Provider::start(&o.writer, &o.output, 2, &o.app)?;
    third.cmd("file.open", json!({"path":source}))?;
    third.command_budget("file.history", json!({"action":"list"}), true, META)?;
    third.command_budget(
        "file.history",
        json!({"action":"list","historyPassword":"Wrong synthetic password"}),
        true,
        META,
    )?;
    let rows = third.cmd(
        "file.history",
        json!({"action":"list","historyPassword":PASSWORD}),
    )?;
    ensure(
        rows["protected"] == true
            && rows["versions"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"] == *original_id)),
        "Protected archive reopen missing",
    )?;
    third.cmd(
        "file.history",
        json!({"action":"capture","label":"Protection retained","historyPassword":PASSWORD}),
    )?;
    ensure(
        fs::read(archive)?.starts_with(b"LUMENHST1"),
        "Later capture removed protection",
    )?;
    third.close()?;
    facts.append(&mut third.facts);
    checks.push("Missing and wrong passwords refuse; correct password reopens and later capture retains protection");
    Ok(())
}
pub(super) fn verify(
    source: &Path,
    archive: &Path,
    source_hash: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    ensure(
        digest(source)? == source_hash
            && archive.metadata()?.permissions().mode() & 0o777 == 0o600
            && archive
                .parent()
                .ok_or("Archive parent")?
                .metadata()?
                .permissions()
                .mode()
                & 0o777
                == 0o700,
        "Source or private permissions changed",
    )?;
    let mut entries = fs::read_dir(archive.parent().ok_or("Archive parent")?)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort();
    ensure(
        entries == ["archive", "lock"],
        "Abandoned archive staging files",
    )?;
    checks.push("All independent sessions preserve source bytes, private permissions and no abandoned staging");
    Ok(())
}

pub(super) fn exercise(
    second: &mut Provider,
    archive: &Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    lock(second, archive, checks)?;
    special_entry(second, archive, checks)?;
    protect(second, archive)
}
