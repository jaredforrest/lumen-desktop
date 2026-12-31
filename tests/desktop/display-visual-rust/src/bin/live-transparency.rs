//! Live translucency policy on mapped native windows, popovers, and Dock.
use lumen_display_visual_fixtures::{
    Raster, Result, Session, copy_tree, ensure, fail, number, pause, round, s, sha_file, wait,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "live-transparency/actions.rs"]
mod actions;
#[path = "live-transparency/coordinates.rs"]
mod coordinates;
#[path = "live-transparency/options.rs"]
mod options;
#[path = "live-transparency/paint.rs"]
mod paint;
#[path = "live-transparency/scenario.rs"]
mod scenario;
#[path = "live-transparency/setup.rs"]
mod setup;

use actions::{check_keyboard_action, check_pointer_action};
use coordinates::state;
use options::Options;
use paint::paint;
fn theme(path: &Path, palette: &Value, mode: &str, reduced: bool) -> Result<()> {
    let value = json!({"font":palette["font"],"palette":palette[mode],"preferences":{"mode":mode,"reduceMotion":true,
                "reduceTransparency":reduced,"dockMagnification":false,"dockSize":48,"dockAutoHide":false}});
    let pending = path.with_extension("pending");
    fs::write(&pending, serde_json::to_vec(&value)?)?;
    fs::rename(pending, path)?;
    Ok(())
}
fn ipc(f: &Session, qml: &Path, method: &str, args: &[&str]) -> Result<String> {
    let mut parts = vec![
        "-p",
        qml.to_str().ok_or("Non UTF-8 QML")?,
        "ipc",
        "call",
        "transparencyAudit",
        method,
    ];
    parts.extend_from_slice(args);
    f.call("quickshell", &parts)
}
fn native(f: &Session, title: &str) -> Result<Option<Value>> {
    Ok(f.window(title)?.filter(|v| v["app_id"] == "org.quickshell"))
}
fn title(name: &str) -> Option<&'static str> {
    match name {
        "remote" => Some("Remote Desktop"),
        "help" => Some("Desktop Help"),
        "session" => Some("Session Options"),
        _ => None,
    }
}
fn geometry(value: &Value) -> Value {
    json!({"window":value["window"],"target":value["target"],"actions":value["actions"],"texts":value["texts"]})
}
fn pointer_event(f: &mut Session, pointer: usize, event: &str) -> Result<()> {
    f.write(pointer, &format!("{event}\n"))?;
    pause(50);
    Ok(())
}
fn move_pointer(f: &mut Session, pointer: usize, x: f64, y: f64) -> Result<()> {
    f.ipc(&format!("seat seat0 cursor set {} {}", x as i64, y as i64))?;
    pointer_event(f, pointer, "m 0.1 0.1")
}
fn main() {
    if let Err(error) = Options::parse().and_then(run) {
        eprintln!("live transparency: {error}");
        std::process::exit(1)
    }
}
fn run(opt: Options) -> Result<()> {
    let original_socket = env::var("SWAYSOCK").ok();
    let mut f = Session::new(&opt.output, &opt.launcher, &opt.sway, "lumen-materials-")?;

    let (assets, palette, appearance, qml) = setup::configure(&mut f, &opt)?;
    let output_rect = setup::compositor(&mut f, &opt)?;
    let pointer = setup::input(&mut f, &opt, &qml)?;
    let mut case = scenario::Case {
        f: &mut f,
        pointer,
        qml: &qml,
        output_rect: &output_rect,
        appearance: &appearance,
        palette: &palette,
    };
    let mut results = Vec::new();
    for mode in ["light", "dark"] {
        for name in &opt.surfaces {
            results.push(case.run(name, mode)?);
        }
    }
    check_log(&f)?;
    let mut hashes = BTreeMap::new();
    for name in [
        "CalendarCard.qml",
        "CalendarCardContent.qml",
        "NotificationCard.qml",
        "Theme.qml",
        "Dock.qml",
    ] {
        hashes.insert(
            format!("shell/{name}"),
            sha_file(&assets.join("shell").join(name))?,
        );
    }
    let result = json!({"passed":true,"effects":opt.effects,"checks":results,"sourceHashes":hashes,
            "liveSocketUnchanged":env::var("SWAYSOCK").ok()==original_socket});
    fs::write(
        f.out.join("result.json"),
        serde_json::to_string_pretty(&result)?,
    )?;
    println!(
        "PASS live transparency {}",
        result["checks"].as_array().unwrap().len()
    );
    Ok(())
}
fn check_log(f: &Session) -> Result<()> {
    let log = fs::read_to_string(f.out.join("shell.log"))?;
    for bad in [
        "ReferenceError",
        "TypeError",
        "Binding loop",
        "Failed to load",
        "PyGIDeprecationWarning",
        "WARN scene:",
    ] {
        ensure(
            !log.contains(bad),
            format!("Shell log contains {bad}: {log}"),
        )?;
    }
    Ok(())
}
