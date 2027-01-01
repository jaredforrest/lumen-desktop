use super::*;

pub(super) fn configure_target(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
) -> Result<(usize, std::path::PathBuf)> {
    // Manual causal diagnostic: the unchanged compositor transaction timeout
    // can expire if this process is descheduled before its immediate press.
    // Such a run refuses to claim the negative; do not retry it into acceptance.
    request(f, &format!("[con_id={id}] floating enable"), None)?;
    request(
        f,
        &format!("[con_id={id}] resize set width 300 px height 200 px"),
        None,
    )?;
    request(f, &format!("[con_id={id}] move position 30 100"), None)?;
    let driver = lock::pinned(f, "wlrctl")?;
    let pointer = f.launch_input_args(
        &driver,
        &["pointer", "move", "0", "0"],
        "clear-probe-pointer.log",
    )?;
    let log = f.options.output.join("clear-probe-pointer.log");
    lock::pointer(f, pointer, &log, 10, "m 0 0\n")?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    let previous = pointer_witness(folder)?["sequence"].as_u64().unwrap_or(0);
    lock::pointer(f, pointer, &log, 11, "m 100 160\n")?;
    wait_pointer_witness(f, folder, previous, (100, 160), (id, "probe-initial"))?;
    Ok((pointer, log))
}

pub(super) fn launch_blocker(
    f: &mut Fixture,
    id: u64,
) -> Result<(usize, u32, u64, u64, std::path::PathBuf)> {
    let other_folder = f.options.output.join("configure-blocker");
    fs::create_dir(&other_folder)?;
    let program = f.sibling("lifecycle-client")?;
    let process = f.launch(
        &program,
        &[
            other_folder.to_str().ok_or("Blocker folder")?,
            "org.example.ConfigureBlocker",
            "--projection-input",
        ],
        "configure-blocker.log",
    )?;
    let pid = f.processes[process].0.id();
    let blocker = wait("independently owned configure participant", || {
        Ok(nodes(f)?
            .into_iter()
            .find(|node| node["pid"] == pid && node["name"] == "Lifecycle document 1")
            .and_then(|node| node["id"].as_u64()))
    })?;
    let target_pid = view(f, id)?["pid"].as_u64().ok_or("Owned target PID")?;
    require(
        target_pid != u64::from(pid)
            && f.processes
                .iter()
                .any(|child| u64::from(child.0.id()) == target_pid),
        "Configure blocker must be a different independently owned process",
    )?;
    Ok((process, pid, blocker, target_pid, other_folder))
}

pub(super) fn configure_blocker(
    f: &mut Fixture,
    blocker: u64,
    other_folder: &std::path::Path,
) -> Result<()> {
    request(f, &format!("[con_id={blocker}] floating enable"), None)?;
    request(
        f,
        &format!("[con_id={blocker}] resize set width 200 px height 180 px"),
        None,
    )?;
    request(
        f,
        &format!("[con_id={blocker}] move position 450 100"),
        None,
    )?;
    wait_true("blocker actual configure allocation", || {
        let client = view(f, blocker)?["window_rect"].clone();
        Ok(fs::read(other_folder.join("allocation-0.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|a| {
                a["width"] == client["width"]
                    && a["height"] == client["height"]
                    && a["width"].as_u64().is_some_and(|w| w > 0)
            }))
    })?;
    Ok(())
}

pub(super) fn move_pending(f: &mut Fixture, id: u64, blocker: u64) -> Result<Value> {
    request(
        f,
        &format!("[con_id={blocker}] resize set width 250 px height 220 px"),
        None,
    )?;
    request(
        f,
        &format!("[con_id={id}] resize set width 400 px height 250 px"),
        None,
    )?;
    request(f, &format!("[con_id={id}] move position 800 400"), None)?;
    request(f, &operation(&view(f, id)?, false)?, None)?;
    let pending = view(f, id)?;
    Ok(pending)
}

pub(super) fn press_pending(
    f: &mut Fixture,
    pending: &Value,
    pointer: usize,
    log: &std::path::Path,
) -> Result<(i64, i64)> {
    let x = pending["rect"]["x"].as_i64().ok_or("Pending x")? + 100;
    let y = pending["rect"]["y"].as_i64().ok_or("Pending y")? + 100;
    lock::pointer(
        f,
        pointer,
        log,
        12,
        &format!("m {} {}\np\nr\n", x - 100, y - 160),
    )?;
    Ok((x, y))
}

pub(super) fn record(
    f: &mut Fixture,
    folder: &std::path::Path,
    Target {
        target_pid,
        pid,
        id,
    }: Target,
    pending: &Value,
    (previous, count): (u64, usize),
) -> Result<(Value, usize)> {
    let witness = pointer_witness(folder)?;
    let observed = clicks(folder)?;
    let target_status = fs::read_to_string(format!("/proc/{target_pid}/status"))?;
    require(
        !target_status
            .lines()
            .any(|line| line.starts_with("State:") && line.contains("T (stopped)")),
        "Input target must remain runnable during held participant negative",
    )?;
    save(
        &f.options.output.join("clear-pending-negative.json"),
        &json!({"target":pending,"witness":witness,"previousSequence":previous,"clicksBefore":count,
                "clicksAfter":observed,"blockerPid":pid,"targetProcessAlive":nodes(f)?.iter().any(|n|n["id"]==id),
                "targetStatus":target_status,"tree":f.tree()?}),
    )?;
    Ok((witness, observed))
}

pub(super) fn fresh_press(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
    PointerDriver { pointer, log }: PointerDriver<'_>,
    Press { x, y, count }: Press,
) -> Result<()> {
    // Re-enter after the held participant is runnable; no deadline changes or sleeps.
    lock::pointer(f, pointer, log, 13, "m -20 -20\n")?;
    let previous = pointer_witness(folder)?["sequence"].as_u64().unwrap_or(0);
    lock::pointer(f, pointer, log, 14, "m 20 20\n")?;
    wait_pointer_witness(f, folder, previous, (x, y), (id, "probe-ready"))?;
    lock::pointer(f, pointer, log, 15, "p\nr\n")?;
    wait_true("fresh exact GTK recipient receives physical press", || {
        Ok(clicks(folder)? == count + 1 && focused(f)? == id)
    })?;
    require_press_at(folder, x, y, &view(f, id)?)?;
    Ok(())
}
