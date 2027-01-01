use super::*;

pub(super) fn clear_journey(f: &mut Fixture, id: u64, folder: &std::path::Path) -> Result<Value> {
    clear::require_foreground(f, id)?;

    let clear = clear::foreground(f, id)?;

    let (count, log, pointer, node) = clear::prepare_click(f, id, folder)?;

    clear::verify_press(
        f,
        id,
        folder,
        PointerDriver { log: &log, pointer },
        (&node, count),
    )?;

    let source = clear::launch_source(f, id)?;

    let source_before = clear::background(f, id, source)?;

    clear::verify_background(f, id, source, &source_before)?;

    Ok(clear)
}

pub(super) fn clear_readiness_probe(
    f: &mut Fixture,
    id: u64,
    folder: &std::path::Path,
) -> Result<()> {
    let (pointer, log) = readiness::configure_target(f, id, folder)?;

    let (process, pid, blocker, target_pid, other_folder) = readiness::launch_blocker(f, id)?;

    readiness::configure_blocker(f, blocker, &other_folder)?;

    request(f, &format!("[con_id={id}] focus"), None)?;
    let count = clicks(folder)?;
    let previous = pointer_witness(folder)?["sequence"].as_u64().unwrap_or(0);
    let paused = OwnedPause::new(f, process)?;
    let pending = readiness::move_pending(f, id, blocker)?;

    let (x, y) = readiness::press_pending(f, &pending, pointer, &log)?;

    let (witness, observed) = readiness::record(
        f,
        folder,
        Target {
            target_pid,
            pid,
            id,
        },
        &pending,
        (previous, count),
    )?;

    require(
        observed == count && !pointer_matches(&witness, previous, x, y, &pending),
        "Controlled immediate press unexpectedly reached pending target; pending-scene negative not established",
    )?;
    paused.signal(libc::SIGCONT)?;
    drop(paused);
    readiness::fresh_press(
        f,
        id,
        folder,
        PointerDriver { pointer, log: &log },
        Press { x, y, count },
    )?;

    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":2,"scope":"Controlled independently owned configure hold exposes pending-tree \
            input gap; fresh exact live GTK pointer witness gates physical press. Original historical timeout remains \
            separate evidence."}),
    )
}

pub(super) fn journey(
    f: &mut Fixture,
    id: u64,
    owned: &[Value],
    initial: &Value,
    origin: &Value,
) -> Result<()> {
    let (other, group_id) = groups::join(f, id, owned)?;

    groups::verify_group(f, id, other, group_id)?;

    groups::select(f, id, other)?;

    groups::together(f, id, other)?;

    revision::reject_stale(f, id)?;

    let (packet, target, revision) = revision::capture(f, id, other)?;

    revision::toggle(f, id, &target, revision, &packet)?;

    revision::refocus(f, id, other)?;

    let (before_fullscreen, fullscreen) = revision::fullscreen(f, id)?;

    revision::exit_fullscreen(f, id)?;

    revision::check_structure(f, origin, initial, &before_fullscreen, &fullscreen)?;

    revision::resume(f, id)?;

    save(
        &f.options.output.join("journey-result.json"),
        &json!({"passed":true,"checks":8,"scope":"Group masks, exact typed witnesses, observed on/off ABA guard, \
            usable foreground fullscreen origin transition and structural restoration"}),
    )?;
    Ok(())
}

pub(super) fn interaction_journey(
    f: &mut Fixture,
    id: u64,
    owned: &[Value],
    folder: &std::path::Path,
) -> Result<()> {
    stacking::close_sibling(f, id, owned)?;

    let (other_folder, program, ordinary, second) = stacking::launch_ordinary(f)?;

    stacking::arrange(f, ordinary, second, &other_folder)?;

    let (pointer, driver) = stacking::launch_pointer(f)?;

    stacking::wait_pointer(f)?;

    let position = clicks::raise(f, id, (folder, &other_folder), driver, ordinary)?;

    clicks::return_focus(f, &other_folder, driver, ordinary, position)?;

    exercise_desktop(f, id, ordinary)?;

    let paired_views = pair::launch_source(f, &program)?;

    let paired_source = pair::identify(f, &paired_views)?;

    let (paired_before, partner_before) = pair::create(f, id, ordinary)?;

    pair::switch(
        f,
        id,
        ordinary,
        paired_source,
        (&paired_before, &partner_before),
    )?;

    pair::leave(f, id, ordinary, &paired_before, &partner_before)?;

    save(
        &f.options.output.join("interaction-result.json"),
        &json!({"passed":true,"checks":12,"pointer":pointer,"scope":"Real GTK pointer recipients, shared stacking, \
            exact production switcher identities, direct fullscreen away/back, assigned paired suspension global \
            activation and saved fullscreen restoration"}),
    )?;
    Ok(())
}

pub(super) fn focus_journey(f: &mut Fixture, id: u64, owned: &[Value]) -> Result<()> {
    let (origin_sibling, current, remote) = focus::launch(f, id, owned)?;

    focus::configure(f)?;

    focus::activate(f, remote)?;

    focus::hide(f, id, remote)?;

    focus::show_desktop(f, id, remote)?;

    focus::restore_desktop(f, id, remote)?;

    focus::close(f, id, current, remote, origin_sibling)?;

    focus::check_origin(f, origin_sibling, remote)?;

    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":5,"scope":"Actual second-output unfocused hide/background restore and Show \
            Desktop focus; focused projection destruction retains effective Space and ordinary current-Space focus \
            without changing origin sibling"}),
    )?;
    Ok(())
}
