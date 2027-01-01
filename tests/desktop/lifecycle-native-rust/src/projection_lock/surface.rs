use super::*;

pub(super) fn unlock(
    f: &mut Fixture,
    lock_process: usize,
    pending: u64,
    watcher: usize,
    source: u64,
) -> Result<()> {
    let input = f.processes[lock_process]
        .0
        .stdin
        .as_mut()
        .ok_or("Lock stdin")?;
    input.write_all(b"u\n")?;
    input.flush()?;
    wait_true("actual protocol unlock", || Ok(!locked(f)?))?;
    wait_true(
        "fresh unlock observation reconciles deferred native assignment",
        || Ok(view(f, pending)?["lumen_all_desktops"]["enabled"] == true),
    )?;
    require(
        f.processes[watcher].alive()?,
        "Assignment watcher exited across real lock/unlock",
    )?;
    require(
        focused(f)? == source,
        "Native unlock failed to restore the distinct source focus",
    )?;
    Ok(())
}

pub(super) fn resume_input(
    f: &mut Fixture,
    process: usize,
    log: &std::path::Path,
    folder: &std::path::Path,
) -> Result<()> {
    pointer(f, process, log, 4, "m 0 0\np\nr\n")?;
    wait_true(
        "projected client input restored without delayed locked press",
        || Ok(clicks(folder)? == 2),
    )?;
    Ok(())
}

pub(super) fn start(f: &mut Fixture, source: u64) -> Result<usize> {
    request(f, &format!("[con_id={source}] focus"), None)?;
    let surface_locker = pinned(f, "projection-lock-client")?;
    let surface_process = f.launch_input(&surface_locker, "actual-surface-lock.log")?;
    wait_true("actual lock surfaces configured", || {
        Ok(
            fs::read_to_string(f.options.output.join("actual-surface-lock.log"))?
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .any(|row| row["ready"] == true)
                && locked(f)?,
        )
    })?;
    Ok(surface_process)
}

pub(super) fn press(
    f: &mut Fixture,
    process: usize,
    log: &std::path::Path,
    folder: &std::path::Path,
) -> Result<()> {
    pointer(f, process, log, 5, "m 0 0\np\nr\n")?;
    wait_true("actual allowed lock surface pointer recipient", || {
        let bytes = fs::read(f.options.output.join("actual-surface-lock.log"))?;
        require(bytes.len() < 65536, "Lock recipient log bound")?;
        let rows = std::str::from_utf8(&bytes)?
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        save(
            &f.options.output.join("allowed-lock-surface-input.json"),
            &json!({"transcript":rows,"gtkPresses":clicks(folder)?,"tree":f.tree()?}),
        )?;
        Ok(rows
            .iter()
            .filter(|row| row["pointer"] == true && row["pressed"] == true && row["button"] == 272)
            .count()
            == 1
            && clicks(folder)? == 2)
    })?;
    Ok(())
}

pub(super) fn capture(f: &mut Fixture) -> Result<()> {
    let screenshot = Command::new("grim")
        .arg(f.options.output.join("native-lock-surface.png"))
        .env_clear()
        .envs(&f.vars)
        .output()?;
    require(
        screenshot.status.success(),
        "Actual lock surface screenshot failed",
    )?;
    Ok(())
}

pub(super) fn release(f: &mut Fixture, surface_process: usize, source: u64) -> Result<()> {
    let input = f.processes[surface_process]
        .0
        .stdin
        .as_mut()
        .ok_or("Surface lock stdin")?;
    input.write_all(b"u\n")?;
    input.flush()?;
    wait_true("actual lock surfaces unlock", || Ok(!locked(f)?))?;
    require(
        focused(f)? == source,
        "Allowed lock surface input changed original return focus",
    )?;
    Ok(())
}

pub(super) fn verify(
    f: &mut Fixture,
    id: u64,
    LockProcess { process, log }: LockProcess<'_>,
    folder: &std::path::Path,
    watcher: usize,
) -> Result<()> {
    pointer(f, process, log, 6, "m 0 0\np\nr\n")?;
    wait_true("actual projection input resumes after lock surface", || {
        Ok(clicks(folder)? == 3 && focused(f)? == id)
    })?;
    require(
        f.processes[watcher].alive()?,
        "Watcher failed across lock surface protocol",
    )?;
    require(
        view(f, id)?["lumen_all_desktops"]["enabled"] == true
            && current_workspace(f)?["name"] == "2",
        "Lock changed retained projection assignment or effective desktop",
    )?;
    Ok(())
}
