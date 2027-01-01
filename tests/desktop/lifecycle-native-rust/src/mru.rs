//! Three real application identities retain activation order through observer/shell loss.
use crate::harness::{Fixture, Options, Result, read, require, save, wait_true};
use serde_json::{Value, json};
use std::{fs, path::Path};
const IDS: [&str; 3] = ["org.example.MruA", "org.example.MruB", "org.example.MruC"];
fn state(f: &Fixture) -> Result<Value> {
    f.state("mruAudit", "last-mru.json")
}
fn physical(f: &Fixture, key: &str) -> Result<()> {
    wait_true("switcher owns keyboard before physical decision", || {
        let current = state(f)?;
        save(
            &f.options.output.join("mru-keyboard-readiness.json"),
            &current,
        )?;
        Ok(current["switcher"]["keyboardReady"] == true)
    })?;
    f.call("wtype", &["-k", key])?;
    Ok(())
}
fn ordered(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| IDS.contains(id))
        .map(str::to_owned)
        .collect()
}
fn order(f: &Fixture, expected: &[&str]) -> Result<()> {
    wait_true("real application activation order", || {
        let value = state(f)?;
        Ok(
            ordered(&value, "history") == expected
                && ordered(&value, "observerHistory") == expected,
        )
    })
}
fn picker(f: &Fixture, action: &str) -> Result<Value> {
    Ok(serde_json::from_str(&f.ipc(
        "desktop",
        "appSwitcher",
        &[action],
    )?)?)
}
fn focus(f: &Fixture, id: &str) -> Result<()> {
    f.call("swaymsg", &[&format!("[app_id=\"{id}\"]"), "focus"])?;
    wait_true("captured native application focus", || {
        save(&f.options.output.join("focus-native-tree.json"), &f.tree()?)?;
        Ok(state(f)?["active"] == id)
    })
}
fn selected(f: &Fixture, id: &str) -> Result<Value> {
    let mut value = picker(f, "begin")?;
    let mut attempts = vec![value.clone()];
    let count = value["items"]
        .as_array()
        .ok_or("Switcher items missing")?
        .len();
    for _ in 0..count {
        if value["key"] == id {
            return Ok(value);
        }
        value = picker(f, "next")?;
        attempts.push(value.clone());
    }
    save(
        &f.options
            .output
            .join(format!("selection-missing-{id}.json")),
        &json!({"requested":id,"attempts":attempts,"state":state(f)?,"tree":f.tree()?}),
    )?;
    Err("Live switcher missing captured application".into())
}
fn client(f: &Fixture, index: usize) -> Result<Value> {
    read(
        &f.options
            .output
            .join(format!("client-{index}/client-state.json")),
    )
}
fn instances(value: &Value, id: &str) -> Result<Value> {
    value["apps"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["appId"] == id))
        .map(|row| row["instanceIds"].clone())
        .ok_or_else(|| "Missing native application instances".into())
}
fn zero(f: &Fixture) -> Result<bool> {
    Ok(state(f)?["apps"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|row| row["appId"] == IDS[1] && row["zeroWindows"] == true)
    }))
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (qml, desktop) = setup::launch_shell(&mut f)?;
    let children = setup::launch_clients(&mut f)?;
    let expected = setup::focus_sequence(&mut f)?;
    let initial = setup::hide_middle(&mut f, &expected)?;
    setup::native_witnesses(&mut f, &children)?;
    let retained = instances(&initial, IDS[1])?;
    save(&f.options.output.join("mru-before.json"), &initial)?;
    exercise_restarts(
        &mut f,
        expected,
        &retained,
        Session {
            desktop,
            children: &children,
            qml: &qml,
        },
        &initial,
    )?;
    exercise_stale_commit(&mut f, &initial, &children)?;
    stale::check_shutdown(&mut f)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":["three independent native app IDs and retained zero-window owner","preview and \
            physical Escape preserve relative MRU","observer restart validates same identities and relative \
            application order","whole shell restart restores observer journal order","physical Return activates and \
            reopens exact retained process once","new native focus takes precedence","dead captured zero-window owner \
            fails closed without replacement"],"scope":"Actual native application MRU restart and captured physical \
            decisions; no injected activation order or host state"}),
    )?;
    Ok(())
}
mod restore;
mod setup;
mod stale;

struct Session<'a> {
    desktop: usize,
    children: &'a [usize],
    qml: &'a std::path::Path,
}
fn exercise_restarts(
    f: &mut Fixture,
    expected: [&'static str; 3],
    retained: &Value,
    Session {
        desktop,
        children,
        qml,
    }: Session<'_>,
    initial: &Value,
) -> Result<()> {
    restore::cancel_preview(f, expected)?;

    restore::restart_observer(f, expected, retained)?;

    restore::restart_desktop(f, desktop, children, qml)?;

    restore::verify_history(f, expected, retained, initial)?;

    let commits = restore::reopen(f, expected)?;

    restore::commit(f, retained, children, commits)?;

    Ok(())
}

fn exercise_stale_commit(f: &mut Fixture, initial: &Value, children: &[usize]) -> Result<()> {
    let original_instances = stale::hide_target(f, initial)?;

    stale::wait_for_owner(f, &original_instances, children)?;

    let commits = stale::remove_owner(f, children)?;

    stale::reject_commit(f, children, &commits)?;

    Ok(())
}
