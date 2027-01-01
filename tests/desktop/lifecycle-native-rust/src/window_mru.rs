//! Exact backing-window selection through restart, duplicate captions and retirement.
use crate::harness::{Fixture, Options, Result, read, require, save, wait, wait_true};
use serde_json::{Value, json};
use std::{fs, path::Path};
const APP: &str = "org.example.MruA";
const OTHER: &str = "org.example.MruC";
use scenarios::{baseline, inventory_proof};
use support::{
    backing, capture, closed, focus, focused, nodes, observation, physical, picker,
    recovery_evidence, retire, same_capture, select, state,
};
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (qml, desktop) = setup::launch_desktop(&mut f)?;
    let (client, owner, first, second, initial) = setup::duplicate_windows(&mut f)?;
    let (other, other_id) = setup::other_application(&mut f, &client)?;
    setup::seed(&mut f, &first, &second, &other_id)?;
    if f.options.scenario == "window-mru-baseline" {
        return baseline(f, desktop, second, other_id);
    }
    let (witness, first_witness) =
        setup::capture_witnesses(&mut f, &other_id, &second, &first, owner)?;
    if f.options.scenario == "window-mru-inventory" {
        return inventory_proof(f, second, other_id);
    }
    setup::cancel_preview(&mut f, &initial, &witness, &first_witness, &other_id)?;
    let restarted_desktop = exercise_restart(
        &mut f,
        (&witness, &second),
        ShellClients {
            owner,
            desktop,
            other,
        },
        &qml,
    )?;
    exercise_overlap(&mut f, &second, &other_id)?;
    exercise_calendar(&mut f, restarted_desktop, &second)?;
    exercise_retirement(&mut f, (&second, &other_id), owner, &first, other)?;
    finish(&mut f)?;
    Ok(())
}
mod calendar;
mod inventory;
mod restart;
mod retirement;
mod setup;

struct ShellClients {
    owner: usize,
    desktop: usize,
    other: usize,
}
fn exercise_restart(
    f: &mut Fixture,
    (witness, second): (&Value, &Value),
    ShellClients {
        owner,
        desktop,
        other,
    }: ShellClients,
    qml: &std::path::Path,
) -> Result<usize> {
    restart::restart_observer(f, witness, second, owner)?;

    let restarted_desktop = restart::restart_shell(
        f,
        ShellClients {
            desktop,
            owner,
            other,
        },
        qml,
        (second, witness),
    )?;

    restart::physical_commit(f, second)?;

    Ok(restarted_desktop)
}

fn exercise_overlap(f: &mut Fixture, second: &Value, other_id: &Value) -> Result<()> {
    let (serial, overlap) = restart::overlap(f, other_id)?;

    let commits = restart::verify_overlap(&overlap, other_id, second)?;

    restart::verify_dispatch(f, second, serial, commits)?;

    restart::fresh_preview(f, second)?;

    Ok(())
}

fn exercise_calendar(f: &mut Fixture, restarted_desktop: usize, second: &Value) -> Result<()> {
    let calendar = calendar::open_calendar(f, restarted_desktop)?;

    let (panel_commits, panel_serial) = calendar::preview(f, second, &calendar)?;

    calendar::commit(f, second, panel_commits, panel_serial)?;

    calendar::close(f, &calendar, restarted_desktop, second)?;

    Ok(())
}

fn exercise_retirement(
    f: &mut Fixture,
    (second, other_id): (&Value, &Value),
    owner: usize,
    first: &Value,
    other: usize,
) -> Result<()> {
    retirement::close_target(f, second, other_id)?;

    let replacement = retirement::create_replacement(f, other_id, owner, first, second)?;

    let (commits, newer) = retirement::replace_during_preview(f, second, &replacement, first)?;

    retirement::restore_focus(f, other_id, other)?;

    retirement::reject_replacement(f, owner, &commits, other_id)?;

    save(
        &f.options.output.join("window-mru-final.json"),
        &json!({"state":state(f)?,"firstConId":first,"capturedSecondConId":second,"retiredReplacement":replacement,
                "newUncaptured":newer,"tree":f.tree()?}),
    )?;
    Ok(())
}

fn finish(f: &mut Fixture) -> Result<()> {
    retirement::check_shutdown(f)?;

    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":["duplicate titles have distinct exact native conID/foreignID/ownedPID \
            witnesses","preview and physical Escape preserve backing-window focus","observer restart preserves \
            captured backing-window identity","whole shell restart restores exact second-window MRU","physical Return \
            targets exact duplicate-title native MRU","closed captured target refuses sibling fallback","same-process \
            replacement cannot inherit stale capture","overlapping begin preserves pending owner and source, \
            dispatches once and permits fresh preview afterward","owned Calendar panel source commits exact \
            application backing window once without external app registration"],"scope":"Native duplicate-title \
            backing-window MRU and captured physical switcher decisions; no modal/space/reference parity claim"}),
    )?;
    for process in f.processes.iter_mut().rev() {
        process.stop()?;
    }
    Ok(())
}
mod scenarios;
mod support;
