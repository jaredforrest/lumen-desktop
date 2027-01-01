use super::*;

pub(super) fn guardrails(
    disabled: &std::path::Path,
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let (code, value) = run_client(disabled, root, address, &["where-am-i"])?;
    expect(
        code == 1 && value["reason"] == "disabled",
        "Packaged default did not refuse reader service",
    )?;
    checks.push("packaged default disabled without reader service");
    let (code, value) = run_client(enabled, root, address, &["--enabled", "where-am-i"])?;
    expect(
        code == 1 && value["reason"] == "unsupported_command",
        "Public command forwarded arbitrary options",
    )?;
    checks.push("public command cannot forward options or arbitrary arguments");
    Ok(())
}

pub(super) fn authority(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 0 && value["accepted"] == true && commands(root)?.len() == 1,
        "Typed command did not dispatch to unique provider",
    )?;
    checks.push("unique owned provider actual typed command");
    write_state(root, LockState::Locked, 2)?;
    let (code, value) = run_client(enabled, root, address, &["read-all"])?;
    expect(
        code == 1 && value["reason"] == "session_unavailable" && commands(root)?.len() == 1,
        "Locked session accepted reading",
    )?;
    checks.push("authoritative locked session rejects reading");
    Ok(())
}

pub(super) fn unknown(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    write_state(root, LockState::Unavailable, 3)?;
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 1 && value["reason"] == "session_unavailable" && commands(root)?.len() == 1,
        "Unknown native capability accepted reading",
    )?;
    checks.push("unknown native capability rejects reading");
    let (code, value) = run_client(enabled, root, address, &["stop"])?;
    expect(
        code == 0 && value["accepted"] == true && commands(root)?.len() == 2,
        "Owned stop was unavailable",
    )?;
    checks.push("safe owned stop remains available with unknown lock authority");
    Ok(())
}

pub(super) fn transition(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    write_state(root, LockState::Unlocked, 1)?;
    File::create(root.join("lock-on-list"))?;
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 1 && value["accepted"] == false && commands(root)?.len() == 2,
        "Lock transition dispatched a read",
    )?;
    fs::remove_file(root.join("lock-on-list"))?;
    checks.push("lock transition during discovery produces zero read dispatch");
    Ok(())
}

pub(super) fn timeout(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    write_state(root, LockState::Unlocked, 1)?;
    File::create(root.join("hang-list"))?;
    let started = Instant::now();
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 1
            && value["reason"] == "provider_timeout"
            && started.elapsed() >= Duration::from_secs(2)
            && started.elapsed() < Duration::from_secs(4)
            && commands(root)?.len() == 2,
        &format!("Withheld discovery did not time out correctly: {value}"),
    )?;
    fs::remove_file(root.join("hang-list"))?;
    checks.push("actual withheld provider reply expires within fixed budget without dispatch");
    Ok(())
}

pub(super) fn missing(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    File::create(root.join("hang-execute"))?;
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 1
            && value["reason"] == "dispatch_unknown"
            && value["dispatched"] == true
            && commands(root)?.len() == 3,
        &format!("Unacknowledged dispatch did not stay ambiguous: {value}"),
    )?;
    fs::remove_file(root.join("hang-execute"))?;
    checks.push("missing command acknowledgement remains explicitly ambiguous and never retries");
    Ok(())
}

pub(super) fn retired(
    enabled: &std::path::Path,
    root: &Path,
    address: &str,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    write_state(root, LockState::Unlocked, 1)?;
    File::create(root.join("drop-name"))?;
    let (code, value) = run_client(enabled, root, address, &["where-am-i"])?;
    expect(
        code == 1 && value["accepted"] == false && commands(root)?.len() == 3,
        "Retired reader owner dispatched a read",
    )?;
    checks.push("reader owner retirement during discovery produces zero dispatch and no retry");
    Ok(())
}
