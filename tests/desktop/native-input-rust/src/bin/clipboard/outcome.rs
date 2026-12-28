use super::*;

fn proc_stat(pid: i32) -> Result<String> {
    Ok(fs::read_to_string(format!("/proc/{pid}/stat"))?
        .rsplit_once(") ")
        .ok_or("Malformed proc stat")?
        .1
        .to_owned())
}
pub(super) fn proc_start(pid: i32) -> Result<String> {
    Ok(proc_stat(pid)?
        .split_whitespace()
        .nth(19)
        .ok_or("Process start identity missing")?
        .to_owned())
}

pub(super) fn report(c: &mut Fixture) -> Result<()> {
    let log = fs::read_to_string(c.f.out.join("shell.log"))?;
    for bad in [
        "ReferenceError:",
        "TypeError:",
        "Failed to load configuration",
    ] {
        ensure(
            !log.contains(bad),
            format!("Shell log contains {bad}: {log}"),
        )?;
    }
    let checks = [
        "New-home consent decline preserves ordinary clipboard without history",
        "Actual launcher enable starts private real Wayland watcher",
        "Selected captured history ID copies exact real clipboard without insertion",
        "Explicit native document paste inserts selected text",
        "Clear and watcher restart leave history empty",
        "Initial nil and same-byte future selections preserve event identity",
        "Retired history ID cannot copy replacement row",
        "Plaintext preferred despite HTML-first order; rich-only offers excluded",
        "Both supported sensitive MIME markers excluded from history despite replacement",
        "Pending pre-clear/replaced/oversize/timed-out transfers excluded",
        "Disable clears history and stops collection while ordinary clipboard works",
        "Clear stop failure revokes consent and reaps actual idle native observer",
        "Clear start failure leaves storage empty and ordinary clipboard intact",
        "Unsupported real Wayland provider cannot complete initial enablement",
        "Transient provider failure retains consent and explicitly reports unavailable collection",
        "Actual paused supervisor rejects queued data after simulated BOOTTIME expiry",
    ];
    fs::write(
        c.f.out.join("result.json"),
        serde_json::to_vec_pretty(&json!({"passed":true,"checks":checks}))?,
    )?;
    println!("{}", c.f.out.join("result.json").display());
    Ok(())
}
