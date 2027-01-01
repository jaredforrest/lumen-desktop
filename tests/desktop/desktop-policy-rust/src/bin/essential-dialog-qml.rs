//! Software-rendered production essential dialog text at constrained sizes and scales.
#[path = "../../../fixture-support/private_runtime.rs"]
mod private_runtime;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn need(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.into().into())
    }
}
#[path = "../offscreen.rs"]
mod offscreen;
use offscreen::*;
fn provider() -> Result<()> {
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let request: Value = serde_json::from_str(&input)?;
    let name = env::args_os()
        .next()
        .and_then(|p| PathBuf::from(p).file_name().map(|n| n.to_owned()))
        .ok_or("Missing provider name")?;
    let response = if request["action"] != "status" {
        if let Ok(path) = env::var("LUMEN_ESSENTIAL_MUTATIONS") {
            writeln!(
                OpenOptions::new().create(true).append(true).open(path)?,
                "{request}"
            )?;
        }
        json!({"error":"Private fixture refuses mutations"})
    } else if name == "lumen-window-pair" {
        json!({"source":{"id":101,"pid":501,"title":"Private captured document with a long descriptive title",
            "output":"HEADLESS-1","pair":{"id":0,"eligible":true,"survivor":false}},"candidates":[]})
    } else if name == "lumen-display-settings" {
        json!({"outputs":[{"name":"HEADLESS-1","label":"Private display","mode":"1280x720@60",
            "modes":["1280x720@60"],"scale":1,"x":0,"y":0}],"pending":"","seconds":0})
    } else {
        return Err("Unknown provider".into());
    };
    println!("{response}");
    Ok(())
}
#[path = "essential-dialog-qml/paint.rs"]
mod paint;
use paint::report;
fn adapt(output: &Path) -> Result<()> {
    for name in ["ForceQuitDialog.qml", "WindowPairPicker.qml"] {
        let file = output.join("desktop").join(name);
        let before = fs::read_to_string(&file)?;
        let after = before
            .replacen("PanelWindow {", "Window {", 1)
            .lines()
            .filter(|line| {
                !line
                    .trim()
                    .starts_with("anchors {top:true;bottom:true;left:true;right:true}")
                    && !line.trim().starts_with("exclusionMode:")
                    && !line.trim().starts_with("WlrLayershell.")
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(file, format!("import QtQuick.Window\n{after}\n"))?;
    }
    Ok(())
}
fn dialog_cases() -> Vec<Value> {
    let mut cases = Vec::new();
    for consumer in ["Force", "Pair", "Displays"] {
        for mode in ["light", "dark"] {
            for scale in [1.0, 1.15, 1.3, 1.5] {
                let sizes = if consumer == "Displays" {
                    [(340, 480), (700, 800)]
                } else {
                    [(700, 480), (1100, 800)]
                };
                for (width, height) in sizes {
                    cases.push(json!({"consumer":consumer,"mode":mode,"scale":scale,"width":width,"height":height}));
                }
            }
        }
    }
    cases
}
fn run(launcher: &Path, font_config: &Path, output: &Path) -> Result<()> {
    need(!output.exists(), "Output path already exists")?;
    fs::create_dir_all(output)?;
    let vars = launcher_env(launcher)?;
    let assets = PathBuf::from(
        vars.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Packaged assets unavailable")?,
    );
    copy_tree(&assets.join("shell"), &output.join("desktop"))?;
    adapt(output)?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let cases = dialog_cases();
    let fixture = include_str!("../../essential_dialog_offscreen.qml")
        .replace("@CASES@", &serde_json::to_string(&cases)?)
        .replace("@PALETTES@", &palette.to_string())
        .replace(
            "@OUTPUT@",
            &Value::String(output.display().to_string()).to_string(),
        );
    let qml = output.join("fixture.qml");
    fs::write(&qml, fixture)?;
    let private_runtime = private_runtime::PrivateRuntime::new()?;
    let environment = environment(output, vars, font_config, private_runtime.path(), &palette)?;
    let (text, runtime_ipc_bytes) = render(output, &qml, environment, &private_runtime)?;
    report(output, &text, runtime_ipc_bytes)
}
const TIMEOUT: u64 = 45;
const TIMEOUT_ERROR: &str = "Essential dialog QML timed out";
const FAILURE: &str = "ESSENTIAL_DIALOG_FAILURE";
const LABEL: &str = "Essential dialog";
fn configure_provider(output: &Path, environment: &mut BTreeMap<String, String>) -> Result<()> {
    let bin = output.join("bin");
    fs::create_dir(&bin)?;
    let exe = env::current_exe()?;
    for name in ["lumen-window-pair", "lumen-display-settings"] {
        symlink(&exe, bin.join(name))?;
    }
    environment.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            bin.display(),
            environment.get("PATH").cloned().unwrap_or_default()
        ),
    );
    environment.insert(
        "LUMEN_ESSENTIAL_MUTATIONS".into(),
        output.join("mutations.jsonl").display().to_string(),
    );
    Ok(())
}
fn main() -> Result<()> {
    let name = env::args_os()
        .next()
        .and_then(|p| PathBuf::from(p).file_name().map(|n| n.to_owned()))
        .ok_or("Name")?;
    if name == "lumen-window-pair" || name == "lumen-display-settings" {
        return provider();
    }
    let mut launcher = None;
    let mut font_config = None;
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("--launcher value")?))
            }
            Some("--font-config") => {
                font_config = Some(PathBuf::from(args.next().ok_or("--font-config value")?))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("--output value")?)),
            _ => return Err("Unknown essential dialog option".into()),
        }
    }
    run(
        &launcher.ok_or("--launcher required")?,
        &font_config.ok_or("--font-config required")?,
        &output.ok_or("--output required")?,
    )
}
