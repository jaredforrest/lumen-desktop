use super::*;

pub(super) fn launch_pointer(
    f: &mut Fixture,
) -> Result<(std::path::PathBuf, std::path::PathBuf, usize)> {
    let driver = pinned(f, "wlrctl")?;
    let log = f.options.output.join("lock-pointer.log");
    let process =
        f.launch_input_args(&driver, &["pointer", "move", "0", "0"], "lock-pointer.log")?;
    pointer(f, process, &log, 1, "m 0 0\n")?;
    request(f, "seat seat0 cursor set 0 0", None)?;
    Ok((driver, log, process))
}

pub(super) fn click_projected(
    f: &mut Fixture,
    id: u64,
    process: usize,
    log: &std::path::Path,
    folder: &std::path::Path,
) -> Result<()> {
    let node = view(f, id)?;
    let point = (
        node["rect"]["x"].as_i64().ok_or("Pointer x")?
            + node["window_rect"]["x"].as_i64().ok_or("Client x")?
            + node["window_rect"]["width"]
                .as_i64()
                .ok_or("Client width")?
                / 2,
        node["rect"]["y"].as_i64().ok_or("Pointer y")?
            + node["window_rect"]["y"].as_i64().ok_or("Client y")?
            + node["window_rect"]["height"]
                .as_i64()
                .ok_or("Client height")?
                / 2,
    );
    pointer(
        f,
        process,
        log,
        2,
        &format!("m {} {}\np\nr\n", point.0, point.1),
    )?;
    wait_true("real pre-lock projected GTK input", || {
        Ok(clicks(folder)? == 1)
    })?;
    Ok(())
}

pub(super) fn focus_source(f: &mut Fixture, id: u64) -> Result<u64> {
    let ordinary_folder = f.options.output.join("lock-source");
    fs::create_dir(&ordinary_folder)?;
    let client = f.sibling("lifecycle-client")?;
    let source_process = f.launch(
        &client,
        &[
            ordinary_folder.to_str().ok_or("Lock source path")?,
            "org.example.MruB",
        ],
        "lock-source.log",
    )?;
    let source_pid = f.processes[source_process].0.id();
    let source = wait("ordinary current-Space lock source", || {
        Ok(nodes(f)?
            .iter()
            .find(|n| n["pid"] == source_pid)
            .and_then(|n| n["id"].as_u64()))
    })?;
    request(f, &format!("[con_id={source}] focus"), None)?;
    require(
        focused(f)? == source && current_workspace(f)?["name"] == "2",
        "Lock source must differ from projected hit target on current Space",
    )?;
    save(
        &f.options.output.join("before-lock-source.json"),
        &json!({"source":source,"target":id,"tree":f.tree()?}),
    )?;
    Ok(source)
}

pub(super) fn lock_session(f: &mut Fixture) -> Result<(std::path::PathBuf, usize)> {
    let locker = pinned(f, "lumen-test-session-lock")?;
    let lock_process = f.launch_input(&locker, "actual-lock.log")?;
    wait_true("actual compositor protocol lock acknowledged", || {
        Ok(
            fs::read_to_string(f.options.output.join("actual-lock.log"))?
                .lines()
                .any(|s| s == "locked")
                && locked(f)?,
        )
    })?;
    Ok((locker, lock_process))
}

pub(super) fn reject_mutations(f: &mut Fixture, id: u64, source: u64) -> Result<(Value, Value)> {
    let before = f.tree()?;
    let seats_before: Value =
        serde_json::from_str(&f.call("swaymsg", &["-t", "get_seats", "-r"])?)?;
    let target = view(f, id)?;
    request(
        f,
        &operation(&target, false)?,
        Some("Projection unavailable while session locked"),
    )?;
    require(
        before == f.tree()?,
        "Locked exact off command mutated native state",
    )?;
    let source_before = view(f, source)?;
    let on_before = f.tree()?;
    request(
        f,
        &operation(&source_before, true)?,
        Some("Projection unavailable while session locked"),
    )?;
    require(
        on_before == f.tree()?,
        "Locked exact on command mutated native state",
    )?;
    Ok((before, seats_before))
}

pub(super) fn defer_assignment(f: &mut Fixture, id: u64) -> Result<(u64, usize)> {
    let pending = nodes(f)?
        .iter()
        .find(|n| n["app_id"] == APP && n["id"] != id)
        .and_then(|n| n["id"].as_u64())
        .ok_or("Pending assignment sibling")?;
    require(
        view(f, pending)?["lumen_all_desktops"]["enabled"] == false,
        "Locked pending witness must begin disabled",
    )?;
    f.call(
        "lumen-spaces",
        &["assign", &format!("wayland:{APP}"), "all"],
    )?;
    let watcher = f.launch(
        Path::new("lumen-spaces"),
        &["watch"],
        "locked-assignment-watch.log",
    )?;
    wait_true("locked watcher ready without command rejection", || {
        Ok(
            fs::read_to_string(f.options.output.join("locked-assignment-watch.log"))?
                .contains("\"ready\":true"),
        )
    })?;
    require(
        f.processes[watcher].alive()?
            && view(f, pending)?["lumen_all_desktops"]["enabled"] == false,
        "Locked assignment mutated native presentation or killed watcher",
    )?;
    Ok((pending, watcher))
}

pub(super) fn shield_click(
    f: &mut Fixture,
    LockProcess { process, log }: LockProcess<'_>,
    before: &Value,
    seats_before: &Value,
    folder: &std::path::Path,
) -> Result<Value> {
    pointer(f, process, log, 3, "m 0 0\np\nr\n")?;
    let after = f.tree()?;
    let seats_after: Value = serde_json::from_str(&f.call("swaymsg", &["-t", "get_seats", "-r"])?)?;
    let capture = Command::new("grim")
        .arg(f.options.output.join("native-lock-shield.png"))
        .env_clear()
        .envs(&f.vars)
        .output()?;
    save(
        &f.options.output.join("locked-projection-input.json"),
        &json!({"before":before,"after":after,"seatsBefore":seats_before,"seatsAfter":seats_after,
                "clicks":clicks(folder)?,"locked":locked(f)?,"captureStatus":capture.status.code(),
                "captureStderr":String::from_utf8_lossy(&capture.stderr)}),
    )?;
    require(
        locked(f)? && clicks(folder)? == 1,
        "Projected client received physical input while native lock active",
    )?;
    Ok(seats_after)
}

pub(super) fn verify_focus(f: &mut Fixture, seats_after: &Value) -> Result<()> {
    let native = nodes(f)?;
    require(
        seats_after.as_array().is_some_and(|seats| {
            seats.iter().all(|seat| {
                seat["focus"] == 0
                    || native
                        .iter()
                        .find(|n| n["id"] == seat["focus"])
                        .is_some_and(|n| !n["foreign_toplevel_identifier"].is_string())
            })
        }),
        "Locked projected hit activated a managed application view",
    )?;
    Ok(())
}
