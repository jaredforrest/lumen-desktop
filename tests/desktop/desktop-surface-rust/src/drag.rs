use crate::harness::{Fixture, Options, Result, pause, require, save, wait_true};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
fn state(f: &Fixture, path: &Path) -> Result<Value> {
    f.state(path, "dragTest")
}
fn ipc(f: &Fixture, path: &Path, method: &str) -> Result<String> {
    f.ipc(path, "dragTest", method, &[])
}
fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}
fn received(value: &Value) -> Vec<String> {
    value["received"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
fn mask(value: &Value) -> usize {
    value["mask"].as_array().map_or(0, Vec::len)
}
fn gesture(
    f: &mut Fixture,
    desktop: &Path,
    peer: &Path,
    x: i64,
    y: i64,
    dx: i64,
    dy: i64,
    cancel: bool,
) -> Result<()> {
    f.cursor(x, y)?;
    for (command, delay) in [
        ("m 1 1".to_owned(), 150),
        ("p".to_owned(), 150),
        ("m 30 20".to_owned(), 150),
        (format!("m {dx} {dy}"), 400),
    ] {
        f.pointer(&format!("{command}\n"))?;
        pause(delay);
    }
    let value = json!({"desktop":state(f,desktop)?,"peer":state(f,peer)?,
            "seats":serde_json::from_str::<Value>(&f.sway(&["-t","get_seats"])?)?,
            "version":serde_json::from_str::<Value>(&f.sway(&["-t","get_version"])?)?});
    save(&f.options.output.join("last-gesture.json"), &value)?;
    if cancel {
        save(
            &f.options.output.join("before-cancel.json"),
            &json!({"desktop":state(f,desktop)?,"peer":state(f,peer)?,
                    "tree":serde_json::from_str::<Value>(&f.sway(&["-t","get_tree"])?)?}),
        )?;
        f.key("Escape")?;
        pause(200);
    }
    f.pointer("r\n")?;
    pause(300);
    Ok(())
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (folder, document, collision, fresh) = setup::seed(&mut f)?;
    let (desktop, peer) = setup::launch(&mut f, &collision, &fresh)?;
    setup::position(&mut f)?;
    let original_layout = outgoing::escape(&mut f, &document, &desktop, &peer)?;
    outgoing::single(&mut f, &document, &desktop, &peer, &original_layout)?;
    outgoing::multiple(
        &mut f,
        &folder,
        &document,
        &desktop,
        &peer,
        &original_layout,
    )?;
    incoming::cancel(&mut f, &folder, &collision, &desktop, &peer)?;
    incoming::confirm(&mut f, &folder, &collision, &fresh, &desktop, &peer)?;
    incoming::background(&mut f, &desktop, &peer)?;
    restored(&mut f, &desktop)?;
    report(&mut f)
}
mod incoming;
mod outgoing;
mod setup;

fn restored(f: &mut Fixture, desktop: &std::path::Path) -> Result<()> {
    wait_true("Restored drag input mask", || {
        let value = state(f, desktop)?;
        Ok(value["external"] == false && mask(&value) == 2)
    })?;
    let clicks = state(f, desktop)?["backgroundClicks"]
        .as_i64()
        .ok_or("Missing click count")?;
    f.cursor(1100, 750)?;
    f.pointer("m 1 1\np\nr\n")?;
    wait_true("First post-drop background click", || {
        Ok(state(f, desktop)?["backgroundClicks"] == clicks + 1)
    })?;
    require(
        mask(&state(f, desktop)?) == 2,
        "Background click wedged mask",
    )?;
    for name in ["desktop", "peer"] {
        let log = fs::read_to_string(f.options.output.join(format!("{name}.log")))?;
        require(
            !["TypeError:", "ReferenceError:", "Failed to load"]
                .iter()
                .any(|marker| log.contains(marker)),
            format!("{name} QML error"),
        )?;
    }
    Ok(())
}

fn report(f: &mut Fixture) -> Result<()> {
    let mut checks = vec![
        "forged tick cannot activate or wedge desktop drag mask",
        "production desktop native offer to separate Qt client",
        "external native offer to desktop folder",
        "confirmation gates copying",
        "Escape cancels incoming copy",
        "confirmed copy creates fresh file",
        "name collisions skipped without overwrite",
        "source originals preserved",
        "source accepted CopyAction",
        "multi-item offer preserves originals",
        "incoming background offer gets cancellable confirmation",
        "first post-drop empty click reaches underlying background",
    ];
    if !f.options.skip_native_escape {
        checks.push("Escape cancels native offer and preserves metadata/files");
    }
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    Ok(())
}
