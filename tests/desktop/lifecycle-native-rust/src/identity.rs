//! Actual QObject identity over separate observer connections and hidden views.
use crate::harness::{Fixture, Options, Result, read, require, save, wait, wait_true};
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::Path};
fn state(f: &Fixture, path: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&f.call(
        "quickshell",
        &[
            "-p",
            path.to_str().ok_or("Observer path")?,
            "ipc",
            "call",
            "identityAudit",
            "status",
        ],
    )?)?)
}
fn expected(f: &Fixture, pid: u32) -> Result<BTreeSet<String>> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    all.into_iter()
        .filter(|node| node["pid"] == pid && node["shell"] == "xdg_shell")
        .map(|node| {
            node["foreign_toplevel_identifier"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .ok_or("Owned view missing ext identifier".into())
        })
        .collect()
}
fn observe(
    f: &Fixture,
    path: &Path,
    epoch: &str,
    ids: &BTreeSet<String>,
    label: &str,
) -> Result<Value> {
    let value = wait(label, || {
        let value = state(f, path)?;
        if value["epoch"] != epoch {
            return Ok(None);
        }
        let rows = value["windows"].as_array().ok_or("Observer windows")?;
        let observed = rows
            .iter()
            .filter_map(|row| row["identifier"].as_str())
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        Ok(
            (rows.len() == ids.len() && observed == *ids && !observed.contains(""))
                .then_some(value),
        )
    })?;
    save(&f.options.output.join(format!("{label}.json")), &value)?;
    Ok(value)
}
fn start_observer(f: &mut Fixture, name: &str, epoch: &str) -> Result<(usize, std::path::PathBuf)> {
    let path = f.options.output.join(format!("{name}.qml"));
    fs::write(
        &path,
        include_str!("../identity-observer.qml").replace("__EPOCH__", epoch),
    )?;
    let index = f.launch(
        Path::new("quickshell"),
        &["-p", path.to_str().ok_or("QML path")?],
        &format!("{name}-{epoch}.log"),
    )?;
    Ok((index, path))
}
pub fn run(options: Options) -> Result<()> {
    let absent = options.scenario == "identity-absent";
    let mut f = Fixture::new(options)?;
    let quickshell = setup::pinned_shell(&mut f)?;
    let (directory, owner, pid, ids) = setup::owned_windows(&mut f)?;
    if absent {
        return setup::missing_capability(&mut f, &ids, owner, pid, &quickshell);
    }
    let (wire, wire_clients) = setup::wire_connections(&mut f, &ids)?;
    let (restarted, restarted_path, second, second_path) = restart_hidden(&mut f, pid, &ids)?;
    let remaining = verify_retirement(
        &mut f,
        &ids,
        &directory,
        pid,
        &restarted_path,
        &second_path,
        &wire_clients,
        owner,
        restarted,
        second,
    )?;
    check_logs(&mut f)?;
    let renderer = check_renderer(&mut f)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"ownedPid":pid,"originalIdentifiers":ids,"remainingAfterOneClose":remaining,"quickshell":quickshell,"wireClient":wire,"wireConnections":wire_clients.len(),"checks":["actual QObject property exactly matches owned PID tree identifier set","same app and duplicate titles have distinct stable identifiers","independent observer connections map to the same ext identifier set","new observer binds while both views are hidden in scratchpad","ordinary closure retires exact QObject identities on both connections","owned process exit leaves both observers empty","four independent actual wire connections retain resources after Closed and receive unavailable empty identity"],"scope":"Actual Quickshell optional property and compositor live/inert resource membership; no title/appId join or mixed switcher routing claim","effectsSoftware":!f.options.effects || renderer.contains("llvmpipe")}),
    )
}
mod observers;
mod setup;

fn check_logs(f: &mut Fixture) -> Result<()> {
    for entry in fs::read_dir(&f.options.output)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.extension().is_some_and(|extension| extension == "log") && name != "sway.log" {
            let log = fs::read_to_string(&path)?;
            require(
                ![
                    "WARN",
                    "TypeError",
                    "ReferenceError",
                    "Binding loop",
                    "CRITICAL",
                ]
                .iter()
                .any(|marker| log.contains(marker)),
                format!("Owned identity client diagnostic: {name}"),
            )?;
        }
    }
    Ok(())
}

fn check_renderer(f: &mut Fixture) -> Result<String> {
    let renderer = fs::read_to_string(f.options.output.join("sway.log"))?;
    if f.options.effects {
        require(
            renderer.contains("llvmpipe"),
            "Effects renderer is not proven software",
        )?;
    }
    Ok(renderer)
}

fn restart_hidden(
    f: &mut Fixture,
    pid: u32,
    ids: &BTreeSet<String>,
) -> Result<(usize, std::path::PathBuf, usize, std::path::PathBuf)> {
    let (first, first_path) = start_observer(f, "observer-first", "first")?;
    observe(f, &first_path, "first", ids, "first-exact-set")?;
    let (second, second_path) = start_observer(f, "observer-second", "independent")?;
    observe(
        f,
        &second_path,
        "independent",
        ids,
        "second-connection-exact-set",
    )?;
    observers::hide_all(f, pid, ids)?;

    f.stop(first)?;
    let (restarted, restarted_path) = start_observer(f, "observer-first", "restarted-hidden")?;
    observe(
        f,
        &restarted_path,
        "restarted-hidden",
        ids,
        "hidden-restart-exact-set",
    )?;
    observe(
        f,
        &second_path,
        "independent",
        ids,
        "independent-hidden-exact-set",
    )?;
    Ok((restarted, restarted_path, second, second_path))
}

fn verify_retirement(
    f: &mut Fixture,
    ids: &BTreeSet<String>,
    directory: &std::path::Path,
    pid: u32,
    restarted_path: &std::path::Path,
    second_path: &std::path::Path,
    wire_clients: &[(usize, String, std::path::PathBuf)],
    owner: usize,
    restarted: usize,
    second: usize,
) -> Result<BTreeSet<String>> {
    let remaining = observers::close_one(f, ids, directory, pid, restarted_path, second_path)?;

    observers::check_retired(&remaining, wire_clients)?;

    observers::stop_owner(f, owner, pid, restarted_path, second_path)?;

    observers::check_exits(f, wire_clients)?;

    f.stop(restarted)?;
    f.stop(second)?;
    Ok(remaining)
}
