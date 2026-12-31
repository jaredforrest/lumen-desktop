//! Shell SIGKILL leaves two dirty GTK documents alive and restores useful controls.
use crate::harness::{Fixture, Options, Result, read, require, save, wait_true};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::time::Instant;
fn probe(f: &Fixture) -> Result<Value> {
    f.state("recoveryProbe", "last-recovery.json")
}
fn document(f: &Fixture, name: &str) -> Result<Value> {
    read(&f.options.output.join(format!("client-{name}.json")))
}
fn windows(f: &Fixture) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    Fixture::nodes(&f.tree()?, &mut all);
    Ok(all
        .into_iter()
        .filter(|node| {
            node["app_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("org.lumen.Recovery"))
        })
        .collect())
}
fn window(f: &Fixture, name: &str) -> Result<Value> {
    windows(f)?
        .into_iter()
        .find(|node| node["app_id"] == format!("org.lumen.Recovery{name}"))
        .ok_or_else(|| format!("Missing recovery window {name}").into())
}
fn identity(pid: u32) -> Result<Value> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .ok_or("Bad proc stat")?
        .1
        .split_whitespace()
        .collect();
    Ok(
        json!({"pid":pid,"startTimeTicks":fields.get(19).ok_or("Missing start time")?.parse::<u64>()?,
        "executable":fs::read_link(format!("/proc/{pid}/exe"))?}),
    )
}
fn focus(f: &Fixture, name: &str) -> Result<()> {
    f.call(
        "swaymsg",
        &[&format!("[app_id=\"org.lumen.Recovery{name}\"]"), "focus"],
    )?;
    wait_true(&format!("native client focus {name}"), || {
        Ok(document(f, name)?["focused"] == true)
    })
}
fn text(f: &Fixture, value: &str) -> Result<()> {
    f.call("wtype", &["-s", "50", value])?;
    Ok(())
}
fn ready(f: &Fixture) -> Result<bool> {
    let value = probe(f)?;
    Ok(value["bars"] == json!(["HEADLESS-1"])
        && value["dockItems"].as_u64().is_some_and(|count| count > 0))
}
fn menu(f: &Fixture) -> Result<()> {
    f.ipc("desktop", "menu", &["Desktop"])?;
    wait_true("captured Desktop menu", || {
        let value: Value = serde_json::from_str(&f.ipc("desktop", "layout", &[])?)?;
        Ok(value
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["menu"] == "Desktop")))
    })
}
fn dock(f: &Fixture) -> Result<()> {
    f.ipc("desktop", "focusDock", &[])?;
    wait_true("dock keyboard capture", || {
        Ok(probe(f)?["popupOwner"]
            .as_str()
            .is_some_and(|value| value.starts_with("dock:")))
    })
}
fn release(f: &Fixture) -> Result<()> {
    f.call("wtype", &["-k", "Escape"])?;
    wait_true("keyboard capture released", || {
        Ok(probe(f)?["popupOwner"] == "")
    })
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let clients = launch_clients(&mut f)?;
    let mut expected = [
        "Synthetic unsaved document A".to_owned(),
        "Synthetic unsaved document B".to_owned(),
    ];
    let before = dirty_documents(&mut f, &clients, &expected)?;
    let qml = f.qml.clone();
    let mut shell = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path UTF-8")?],
        "shell-0.log",
    )?;
    wait_true("initial useful shell", || ready(&f))?;
    let mut receipts = Vec::new();
    for (cycle, held) in ["menu", "dock"].iter().enumerate() {
        let old_pid = crash::kill_shell(&mut f, shell, held, cycle, &mut expected)?;
        let (new_shell, elapsed) = crash::restart(&mut f, &qml, cycle)?;
        shell = new_shell;
        crash::verify_typing(&mut f, cycle, &mut expected)?;
        crash::verify_clients(&mut f, &clients, &before, &expected)?;
        receipts.push(json!({"held":held,"killedShellPid":old_pid,"restartedShellPid":f.processes[shell].0.id(),
                    "recoverySeconds":elapsed}));
    }
    f.call(
        "grim",
        &[f.options
            .output
            .join("recovered.png")
            .to_str()
            .ok_or("Capture path UTF-8")?],
    )?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"cycles":receipts,
        "checks":["actual SIGKILL while menu and Dock hold capture","dirty GTK documents survive both crashes",
        "client process and compositor container identities retained",
            "native keyboard works during outage and after recovered capture",
        "menu usable within five seconds after explicit restart"],
        "scope":"Private compositor and explicit supervisor restart; no actual systemd user manager"}),
    )?;
    Ok(())
}
use std::os::unix::process::ExitStatusExt;
mod crash;

fn launch_clients(f: &mut Fixture) -> Result<Vec<(&'static str, usize)>> {
    f.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
    let client = f.sibling("recovery-client")?;
    let output = f.options.output.display().to_string();
    let mut clients = Vec::new();
    for name in ["A", "B"] {
        clients.push((
            name,
            f.launch(&client, &[&output, name], &format!("client-{name}.log"))?,
        ));
    }
    wait_true("two native GTK documents", || Ok(windows(f)?.len() == 2))?;
    Ok(clients)
}

fn dirty_documents(
    f: &mut Fixture,
    clients: &[(&'static str, usize)],
    expected: &[String; 2],
) -> Result<Vec<Value>> {
    for (index, name) in ["A", "B"].iter().enumerate() {
        focus(f, name)?;
        text(f, &expected[index])?;
        wait_true(&format!("dirty document {name}"), || {
            Ok(document(f, name)?["text"] == expected[index]
                && document(f, name)?["modified"] == true)
        })?;
    }
    let before = clients.iter().map(|(name,index)| -> Result<Value> {
        let pid = f.processes[*index].0.id();
        Ok(json!({"name":name,"identity":identity(pid)?,"container":window(f,name)?["id"],
                    "document":document(f,name)?}))
    }).collect::<Result<Vec<_>>>()?;
    Ok(before)
}
