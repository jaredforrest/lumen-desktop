use super::*;

pub(super) fn expire(c: &mut Fixture) -> Result<usize> {
    let watcher = watcher_pid(c)?;
    let identity = proc_start(watcher)?;
    let old_log = fs::read_to_string(c.f.out.join("watcher.log"))?.len();
    let task = pause_watcher(watcher, &identity)?;
    let paused = (|| -> Result<()> {
        let queued = c.producer("Synthetic queued past retention", None, 0)?;
        wait("queued transfer", 12, || {
            Ok(fs::read_to_string(&queued)?
                .contains("send text/")
                .then_some(()))
        })?;
        pause(100);
        fs::write(c.f.out.join("clock-offset"), "61")?;
        Ok(())
    })();
    if PathBuf::from(format!("/proc/{watcher}/stat")).exists() {
        ensure(
            proc_start(watcher)? == identity,
            "Watcher identity changed while paused",
        )?;
        task.send(libc::SIGCONT)?;
    }
    paused?;
    Ok(old_log)
}

pub(super) fn cleanup(c: &mut Fixture, old_log: usize) -> Result<()> {
    wait("expired queue rejection", 12, || {
        let log = fs::read_to_string(c.f.out.join("watcher.log"))?;
        Ok(log
            .get(old_log..)
            .unwrap_or("")
            .lines()
            .filter(|line| line.starts_with('{'))
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .any(|v| v["recorded"] == false)
            .then_some(()))
    })?;
    ensure(empty(c)?, "Paused supervisor refreshed expired queued data")?;
    c.pointer("Disable History")?;
    wait("final disable", 12, || {
        let v = c.state()?;
        Ok((v["busy"] == false && v["enabled"] == false).then_some(()))
    })?;
    let folder = c.f.root.path().join("state/lumen-desktop/clipboard");
    ensure(
        fs::read_dir(&folder)?.next().is_none(),
        "Clipboard data persisted after revocation",
    )?;
    Ok(())
}

fn pause_watcher(watcher: i32, identity: &str) -> Result<Process> {
    let task = Process::pin(watcher.try_into()?)?;
    ensure(
        proc_start(watcher)? == identity,
        "Watcher changed before pause",
    )?;
    task.send(libc::SIGSTOP)?;
    Ok(task)
}
