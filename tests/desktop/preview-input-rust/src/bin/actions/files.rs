use super::*;

pub(super) fn choose(t: &mut Test, one: &std::path::Path) -> Result<()> {
    t.ipc("closePreview", &[])?;
    t.ipc("choose", &[&s(one)])?;
    wait("Files selection", 12, || {
        Ok((t.state()?["current"] == s(one)).then_some(()))
    })?;
    t.ipc("applications", &[])?;
    wait("Files captured chooser", 12, || {
        Ok(t.state()?["applications"]
            .as_object()
            .filter(|a| !a.is_empty())
            .cloned())
    })?;
    Ok(())
}

pub(super) fn pause_helper(t: &mut Test) -> Result<Paused> {
    let mut pids = Vec::new();
    descendants(t.shell, &mut pids)?;
    let helper_name = PathBuf::from(
        t.f.env
            .get("LUMEN_FILES_BIN")
            .ok_or("Files helper missing")?,
    )
    .file_name()
    .ok_or("Files helper name")?
    .to_string_lossy()
    .into_owned();
    let pid = pids
        .into_iter()
        .find(|v| {
            fs::read(format!("/proc/{v}/cmdline")).is_ok_and(|b| {
                b.windows(helper_name.len())
                    .any(|w| w == helper_name.as_bytes())
            })
        })
        .ok_or("Owned Files provider PID")?;
    let paused = Paused(Process::pin(pid)?);
    let mut owned = Vec::new();
    descendants(t.shell, &mut owned)?;
    ensure(owned.contains(&pid), "Files provider left fixture")?;
    paused.0.send(libc::SIGSTOP)?;
    Ok(paused)
}

pub(super) fn replace(
    t: &mut Test,
    one: &std::path::Path,
    replacement: &std::path::Path,
    paused: Paused,
) -> Result<()> {
    image(replacement, [128, 0, 128])?;
    fs::rename(replacement, one)?;
    t.click("files", "Private Preview Observer")?;
    drop(paused);
    wait("Files stale action refused", 12, || {
        Ok(t.state()?["fileErrors"]
            .as_array()
            .filter(|a| {
                a.iter().any(|e| {
                    e.as_str()
                        .is_some_and(|s| s.contains("The selected file changed"))
                })
            })
            .cloned())
    })?;
    ensure(
        t.records("opened.jsonl")?.len() == 2,
        "Stale Files chooser dispatched",
    )?;
    t.check("Files chooser rejects replacement after actual queued selection while owned provider paused");
    Ok(())
}

pub(super) fn refresh(t: &mut Test, two: &std::path::Path) -> Result<()> {
    t.ipc("refresh", &[])?;
    wait("refreshed Files", 12, || {
        Ok(t.state()?["ready"].as_bool().filter(|v| *v))
    })?;
    t.ipc("choose", &[&s(two)])?;
    t.ipc("applications", &[])?;
    wait("fresh Files chooser", 12, || {
        Ok(t.state()?["applications"]
            .as_object()
            .filter(|a| !a.is_empty())
            .cloned())
    })?;
    let chooser = t.state()?["applications"].clone();
    t.ipc("refresh", &[])?;
    wait("unchanged-source background refresh", 12, || {
        Ok(t.state()?["ready"].as_bool().filter(|v| *v))
    })?;
    ensure(
        t.state()?["applications"] == chooser,
        "Background refresh changed chooser",
    )?;
    Ok(())
}

pub(super) fn open(t: &mut Test, two: &std::path::Path) -> Result<()> {
    t.click("files", "Private Preview Observer")?;
    wait("Files Open With observer", 12, || {
        Ok((t.records("opened.jsonl")?.len() == 3).then_some(()))
    })?;
    let opened = t.records("opened.jsonl")?;
    ensure(
        opened
            .last()
            .and_then(|v| v[0].as_str())
            .is_some_and(|v| v == s(two) || v == uri(two)),
        "Fresh Files observer target changed",
    )?;
    t.check("Fresh Files chooser dispatches exact registered private observer after stale refusal");
    Ok(())
}
