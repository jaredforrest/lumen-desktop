use super::*;
pub(super) fn hang(t: &mut Test) -> Result<i32> {
    t.pointer("Files")?;
    t.query("neighbor")?;
    t.settled("neighbor")?;
    let pid = t.provider_pid()?;
    unsafe { libc::kill(pid, libc::SIGSTOP) };
    let before = t.logs()?.len();
    t.query("beta")?;
    wait("hung query dispatched", 12, || {
        Ok(t.logs()?
            .iter()
            .skip(before)
            .any(|r| r["kind"] == "request" && r["data"]["query"] == "beta")
            .then_some(()))
    })?;
    Ok(pid)
}
pub(super) fn timeout(t: &mut Test, pid: i32) -> Result<()> {
    wait("bounded hung provider deadline", 12, || {
        let st = t.state()?;
        Ok((st["available"] == false
            && st["error"]
                .as_str()
                .is_some_and(|s| s.contains("unavailable") || s.contains("timed out")))
        .then_some(()))
    })?;
    ensure(
        t.rows()?.is_empty() && t.state()?["searching"] == false,
        "Hung provider retained rows",
    )?;
    unsafe { libc::kill(pid, libc::SIGKILL) };
    wait("hung provider recovery", 12, || {
        let st = t.state()?;
        Ok((st["available"] == true && st["searching"] == false).then_some(()))
    })?;
    ensure(t.opened()?.len() == 2, "Hung provider retried action")?;
    t.check("SIGSTOP provider retires cached actions within bounded deadline and recovers without open retry");
    Ok(())
}
pub(super) fn pending(t: &mut Test) -> Result<()> {
    t.pointer("Files")?;
    t.query("quoted")?;
    t.settled("quoted")?;
    t.marker("hold-open-quoted ; café.txt")?;
    t.marker("defer-stop")?;
    t.key(&["-k", "Return"])?;
    wait("pending open acknowledgement", 12, || {
        Ok((t.opened()?.len() == 3 && t.state()?["opening"] == true).then_some(()))
    })?;
    t.key(&["-k", "Escape"])?;
    wait("dismiss pending action", 12, || {
        Ok((t.state()?["visible"] == false).then_some(()))
    })?;
    Ok(())
}
pub(super) fn reply(t: &mut Test) -> Result<()> {
    t.reopen()?;
    t.pointer("Files")?;
    t.query("neighbor")?;
    t.unmarker("hold-open-quoted ; café.txt")?;
    wait("retired action reply", 12, || {
        Ok(t.logs()?
            .iter()
            .any(|r| r["kind"] == "released" && r["data"]["action"] == "open")
            .then_some(()))
    })?;
    t.unmarker("defer-stop")?;
    t.settled("neighbor")?;
    ensure(
        t.state()?["visible"] == true && t.opened()?.len() == 3 && t.state()?["opening"] == false,
        "Retired reply altered new invocation",
    )?;
    t.check("retired open acknowledgement cannot dismiss new invocation or retry action");
    Ok(())
}
pub(super) fn observer(t: &mut Test) -> Result<()> {
    let external: usize = fs::read_to_string(t.f.out.join("external.pid"))?
        .trim()
        .parse()?;
    let stat = fs::read_to_string(format!("/proc/{external}/stat"))?;
    ensure(
        !stat
            .rsplit_once(") ")
            .ok_or("external stat")?
            .1
            .starts_with('Z'),
        "External launch observer died",
    )?;
    t.check("external launch observer survives exact provider retirement");
    Ok(())
}
