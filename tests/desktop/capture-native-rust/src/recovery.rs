use super::*;

pub(super) fn relink(
    f: &mut Session,
    graph: &mut Graph,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    graph.unlink()?;
    wait("actual graph unlink retires dot", 15, || {
        let value = state(f, shell)?;
        Ok((available(&value)
            && value["capture"]["rows"]
                .as_array()
                .is_some_and(Vec::is_empty)
            && value["bar"]["indicator"]["visible"] != true)
            .then_some(()))
    })?;
    checks.push(CHECKS[6]);
    graph.link()?;
    wait("fresh graph observation", 15, || {
        Ok((state(f, shell)?["bar"]["indicator"]["visible"] == true).then_some(()))
    })?;
    Ok(())
}

pub(super) fn hold(f: &mut Session) -> Result<Value> {
    fs::write(f.out.join("hold-capture"), "")?;
    let facts = wait("exact held observation child", 15, || {
        let path = f.out.join("held-child.json");
        Ok(if path.exists() {
            Some(serde_json::from_slice::<Value>(&fs::read(path)?)?)
        } else {
            None
        })
    })?;
    Ok(facts)
}

pub(super) fn verify_parent(
    facts: &Value,
    child_pid: i64,
    start: &str,
    shell_pid: u32,
) -> Result<()> {
    let proc_stat = fs::read_to_string(format!("/proc/{child_pid}/stat"))?;
    let fields = proc_stat
        .rsplit_once(") ")
        .ok_or("Malformed held-child stat")?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    ensure(
        fields.get(19).copied() == Some(start),
        "Held child start changed",
    )?;
    ensure(
        fields.get(1).and_then(|v| v.parse::<u32>().ok()) == Some(shell_pid),
        "Held child parent is not shell",
    )?;
    ensure(
        facts["parent"].as_u64() == Some(shell_pid as u64),
        "Held child record parent mismatch",
    )?;
    Ok(())
}

pub(super) fn expire(
    f: &mut Session,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
    child_pid: i64,
    start: &str,
) -> Result<()> {
    wait("natural observation expiry", 15, || {
        let value = state(f, shell)?;
        Ok((!available(&value) && value["bar"]["indicator"]["visible"] != true).then_some(()))
    })?;
    checks.push(CHECKS[7]);
    fs::remove_file(f.out.join("hold-capture"))?;
    let proc_stat = fs::read_to_string(format!("/proc/{child_pid}/stat"))?;
    ensure(
        proc_stat
            .rsplit_once(") ")
            .ok_or("Malformed held child")?
            .1
            .split_whitespace()
            .nth(19)
            == Some(start),
        "Held child reused",
    )?;
    unsafe {
        libc::kill(child_pid as i32, libc::SIGKILL);
    }
    Ok(())
}

pub(super) fn recover(
    f: &mut Session,
    graph: &mut Graph,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    wait("fresh generation recovery", 15, || {
        Ok((state(f, shell)?["bar"]["indicator"]["visible"] == true).then_some(()))
    })?;
    checks.push(CHECKS[8]);
    graph.close();
    wait("private provider disappearance", 15, || {
        let value = state(f, shell)?;
        Ok((!available(&value) && value["bar"]["indicator"]["visible"] != true).then_some(()))
    })?;
    checks.push(CHECKS[9]);
    Ok(())
}
