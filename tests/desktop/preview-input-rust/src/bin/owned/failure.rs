use super::*;

pub(super) fn pause_quick(t: &mut Test, fresh_resource: &std::path::Path) -> Result<u32> {
    let (quick_pid, quick_start) = resource_pid(fresh_resource)?;
    let task = Process::pin(quick_pid)?;
    ensure(
        stat_start(quick_pid)? == quick_start,
        "Quick preview process identity changed",
    )?;
    task.send(libc::SIGSTOP)?;
    t.paused.insert(quick_pid, task);
    t.call("startPreview", &["quick", &s(&t.docs.join("video.mkv"))])?;
    t.wait_state("quick", "stopped preview request", |v| {
        v["controller"]["busy"] == true
    })?;
    t.call("focusFiles", &[])?;
    t.key(&["-M", "ctrl", "-k", "2", "-m", "ctrl"])?;
    t.call("refreshRows", &[])?;
    t.wait_state("files", "folder controls while preview stopped", |v| {
        v["ready"] == true
    })?;
    t.wait_state("quick", "preview deadline", |v| {
        v["result"]["error"].as_str().is_some_and(|s| !s.is_empty())
            && v["controller"]["busy"] == false
    })?;
    Ok(quick_pid)
}

pub(super) fn check_retired(t: &mut Test, quick_pid: u32) -> Result<()> {
    wait("owned stalled preview termination", 20, || {
        Ok((!PathBuf::from(format!("/proc/{quick_pid}")).exists()).then_some(()))
    })?;
    t.paused.remove(&quick_pid);
    ensure(
        t.state("files")?["ready"] == true && t.state("quick")?["source"] == "",
        "Stopped preview affected folder or revived source",
    )?;
    t.check("Actual SIGSTOP preview reaches bounded unavailable state without stopping folder controls or retrying \
        stale reads");
    Ok(())
}

pub(super) fn oversized(t: &mut Test) -> Result<()> {
    let large = t.docs.join("large.mkv");
    fs::File::create(&large)?.set_len(64 * 1024 * 1024 + 1)?;
    t.call("startPreview", &["quick", &s(&large)])?;
    t.wait_state("quick", "oversize refusal", |v| {
        v["result"]["error"].as_str().is_some_and(|s| !s.is_empty())
    })?;
    ensure(
        t.state("quick")?["source"] == ""
            && t.state("quick")?["result"]["uri"]
                .as_str()
                .is_none_or(|s| s.is_empty()),
        "Oversize used mutable URI",
    )?;
    t.check("Oversized resources fail without mutable original-URI fallback");
    Ok(())
}
