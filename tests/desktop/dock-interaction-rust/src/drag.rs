mod running;
use running::*;
mod cancellation;
use crate::harness::{Fixture, Options, Result, pause, require, wait_true};
use cancellation::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;

fn writes(f: &Fixture) -> Result<usize> {
    let path = f.options.output.join("writes.jsonl");
    Ok(if path.exists() {
        fs::read_to_string(path)?.lines().count()
    } else {
        0
    })
}
fn keys(state: &Value) -> Vec<String> {
    state["keys"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
fn center(f: &Fixture, key: &str) -> Result<(i64, i64)> {
    let value = f.state()?;
    let index = keys(&value)
        .iter()
        .position(|item| item == key)
        .ok_or("Missing Dock item")?;
    let width = value["width"].as_f64().ok_or("Missing width")?;
    let slot = value["slot"].as_f64().ok_or("Missing slot")?;
    Ok((
        ((1920.0 - width) / 2.0 + 12.0 + (index as f64 + 0.5) * slot).round() as i64,
        1030,
    ))
}
fn button(f: &mut Fixture, code: &str) -> Result<()> {
    f.pointer(&format!("{code}\n"))?;
    pause(100);
    Ok(())
}
fn press(f: &mut Fixture, position: &mut (i64, i64), key: &str) -> Result<()> {
    let (x, y) = center(f, key)?;
    f.move_to(position, x, y)?;
    button(f, "p")
}
fn outside(f: &mut Fixture, position: &mut (i64, i64)) -> Result<()> {
    f.move_to(position, 30, 500)
}
fn reset(f: &Fixture) -> Result<()> {
    f.ipc("reset", &[])?;
    wait_true("Dock reset", || {
        let value = f.state()?;
        Ok(value["ready"] == true && value["busy"] == false)
    })?;
    pause(150);
    Ok(())
}
fn app_window<'a>(value: &'a Value, app: &str) -> Option<&'a Value> {
    if value["app_id"] == app {
        return Some(value);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = value[key].as_array() {
            for child in children {
                if let Some(found) = app_window(child, app) {
                    return Some(found);
                }
            }
        }
    }
    None
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options, include_str!("../dock-drag.qml"))?;
    let (service, qml, shell) = init(&mut f)?;
    let mut position = (960, 540);
    let mut checks = Vec::new();
    required(&mut f, &mut position)?;
    checks.push("Required-item press across neighbours cannot activate a bystander");
    escape(&mut f, &mut position)?;
    checks.push("Escape cancels held drag without writes or activation");
    cancel(&mut f, &mut position)?;
    checks.push("Busy, removed, and same-ID replacement cancel captured pointer intent");
    remove(&mut f, &mut position)?;
    checks.push("Cross-neighbour app drag-out persists only intended pin removal and preserves unknown pins");
    restart(&mut f, shell, &qml)?;
    checks.push("Removal survives private shell restart");
    applications(&mut f, &service, &mut position, &mut checks)?;
    validate_logs(&mut f)?;
    report(&f, &checks)?;
    Ok(())
}
fn documents(f: &mut Fixture) -> Result<()> {
    fs::write(
        f.options.output.join("Fixture A.desktop"),
        "[Desktop Entry]\nName=Fixture A\nType=Application\nExec=true\n",
    )?;
    fs::write(
        f.options.output.join("Original report.txt"),
        "original file remains",
    )?;
    fs::create_dir(f.options.output.join("Original folder"))?;
    Ok(())
}
fn validate_logs(f: &mut Fixture) -> Result<()> {
    f.screenshot("accepted.png")?;
    for name in ["dock", "dock-restart"] {
        let log = fs::read_to_string(f.options.output.join(format!("{name}.log")))?;
        require(
            ![
                "ReferenceError",
                "TypeError",
                "Binding loop",
                "Failed to load",
            ]
            .iter()
            .any(|marker| log.contains(marker)),
            format!("{name} QML error"),
        )?;
    }
    Ok(())
}
type Position = (i64, i64);
fn report(f: &Fixture, checks: &[&str]) -> Result<()> {
    let source = f.options.source.join("res/lumen-desktop/shell/Dock.qml");
    let digest = hex::encode(Sha256::digest(fs::read(source)?));
    let revision = f.call(
        "git",
        &[
            "-C",
            f.options.source.to_str().ok_or("Source path")?,
            "rev-parse",
            "HEAD",
        ],
    )?;
    let result = json!({"passed":true,"checks":checks,"sourceDigest":digest,"finalState":f.state()?,
            "sourceRevision":revision,"writes":writes(f)?,
            "liveSocketUnchanged":env::var("SWAYSOCK").unwrap_or_default()!=f.env["SWAYSOCK"]});
    fs::write(
        f.options.output.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    Ok(())
}
fn init(f: &mut Fixture) -> Result<(std::path::PathBuf, String, usize)> {
    f.start_sway()?;
    let service = f.install_stub()?;
    documents(f)?;
    let qml = f.qml.display().to_string();
    let shell = f.launch("quickshell", &["-p", &qml], "dock", false)?;
    wait_true("Dock settings", || {
        let value = f.state()?;
        Ok(value["ready"] == true && value["busy"] == false)
    })?;
    pause(500);
    f.start_pointer()?;
    Ok((service, qml, shell))
}
fn restart(f: &mut Fixture, shell: usize, qml: &str) -> Result<()> {
    f.stop(shell);
    let _shell = f.launch("quickshell", &["-p", &qml], "dock-restart", false)?;
    wait_true("Dock restart", || {
        let value = f.state()?;
        Ok(value["ready"] == true && value["busy"] == false)
    })?;
    require(
        f.state()?["pins"] == json!(["fixture-b", "unknown-retained"]),
        "Pin removal lost after restart",
    )?;
    Ok(())
}
fn applications(
    f: &mut Fixture,
    service: &std::path::Path,
    position: &mut Position,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let original_window = launch_app(f, service)?;
    unpin(f, position, original_window)?;
    checks.push(
        "Running application remains available after its pin is removed, with its actual native window unchanged");
    running(f, position)?;
    checks.push("An unpinned running application cannot be removed by dragging out");
    aliases(f, position)?;
    originals(f)?;
    checks.push(
        "File and folder drag-out changes only persisted aliases; original resources survive",
    );
    Ok(())
}
